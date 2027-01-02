//! The new ways of working against the normal ones, through the real toolbox on real files: the same task done the
//! old way (what a model did before) and the new way. Each scenario counts the calls (turns, since a model reads
//! every result before its next call) and the bytes it reads back; run with `--nocapture` for the table.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::format_push_string
)]

use serde_json::{Value, json};
use vivianne_tools::Toolbox;

/// What a run of tool calls cost: how many, and how many bytes the model had to read.
#[derive(Default)]
struct Cost {
    calls: usize,
    bytes: usize,
}

struct Run {
    toolbox: Toolbox,
    cost: Cost,
}

impl Run {
    /// The conventional tools: the experiment off.
    fn classic(root: &std::path::Path) -> Self {
        Self::with(root, false)
    }

    /// The same box with the experiment on.
    fn economy(root: &std::path::Path) -> Self {
        Self::with(root, true)
    }

    fn with(root: &std::path::Path, on: bool) -> Self {
        let toolbox = Toolbox::coding(root);
        toolbox.set_economy(on);
        Self {
            toolbox,
            cost: Cost::default(),
        }
    }

    async fn call(&mut self, name: &str, args: Value) -> String {
        let out = self
            .toolbox
            .execute(name, &args)
            .await
            .expect("a tool")
            .content;
        self.cost.calls += 1;
        self.cost.bytes += out.len();
        out
    }
}

/// A copy of some of this crate's own source files, the real thing a model reads.
fn project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-ab-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in [
        "grep.rs",
        "results.rs",
        "read_text.rs",
        "skills.rs",
        "pack.rs",
        "secrets.rs",
    ] {
        std::fs::copy(from.join(file), dir.join("src").join(file)).unwrap();
    }
    dir
}

fn cat(file: &str) -> String {
    if cfg!(windows) {
        format!("Get-Content {file}")
    } else {
        format!("cat {file}")
    }
}

fn report(title: &str, old: &Cost, new: &Cost) {
    println!(
        "{title:<44} turns {:>2} -> {:>2}   bytes read {:>7} -> {:>7} ({:+.0}%)",
        old.calls,
        new.calls,
        old.bytes,
        new.bytes,
        (new.bytes as f64 / old.bytes as f64 - 1.0) * 100.0
    );
}

/// A failing build log: a long run of progress lines, then one error that names a real line of a real file.
fn failing_log(dir: &std::path::Path) {
    let mut log = String::new();
    for i in 0..700 {
        log.push_str(&format!(
            "   Compiling crate-number-{i} v0.{i}.0 (/home/dev/.cargo/registry/src/crate-{i})\n"
        ));
        if i % 90 == 0 {
            log.push_str("warning: unused import: `std::fmt`\n --> src/pack.rs:1:5\n");
        }
    }
    log.push_str("error[E0308]: mismatched types\n  --> src/pack.rs:12:9\n   |\n12 |     let x: u32 = \"no\";\n   |            ---   ^^^^ expected `u32`\n\nerror: could not compile `app` (lib) due to 1 previous error\n");
    std::fs::write(dir.join("build.log"), log).unwrap();
}

#[tokio::test]
async fn edit_then_check_is_one_turn_and_a_short_failure() {
    let dir = project("verify");
    failing_log(&dir);
    let check = format!("{}; exit 1", cat("build.log"));
    // Before: edit, then a shell call for the check.
    let mut old = Run::classic(&dir);
    old.call(
        "edit",
        json!({"path": "src/pack.rs", "old_string": "pub fn pack", "new_string": "pub fn pack"}),
    )
    .await;
    let raw = old.call("shell", json!({"command": check})).await;
    // After: the check rides with the edit.
    let mut new = Run::economy(&dir);
    let out = new
        .call("edit", json!({"path": "src/pack.rs", "old_string": "pub fn pack", "new_string": "pub fn pack", "verify": check}))
        .await;
    report(
        "edit + failing check (700-line build log)",
        &old.cost,
        &new.cost,
    );
    assert!(
        raw.len() > 40_000,
        "the old way reads the whole log: {}",
        raw.len()
    );
    assert!(
        out.contains("FAIL (exit 1)")
            && out.contains("mismatched types")
            && out.contains("src/pack.rs:12")
    );
    assert!(
        out.contains("let x")
            || out.contains("pub fn")
            || out.contains("source at the failing lines"),
        "{out}"
    );
    assert_eq!(new.cost.calls, 1);
    assert!(
        new.cost.bytes * 8 < old.cost.bytes,
        "{} vs {}",
        new.cost.bytes,
        old.cost.bytes
    );
}

#[tokio::test]
async fn a_passing_check_is_one_line() {
    let dir = project("pass");
    let mut log = "running 1 test\n".to_owned();
    for i in 0..500 {
        log.push_str(&format!("test module_{i}::case ... ok\n"));
    }
    log.push_str("test result: ok. 500 passed; 0 failed\n");
    std::fs::write(dir.join("t.log"), log).unwrap();
    let mut old = Run::classic(&dir);
    old.call("shell", json!({"command": cat("t.log")})).await;
    let mut new = Run::economy(&dir);
    let out = new
        .call("shell", json!({"command": cat("t.log"), "compact": true}))
        .await;
    report("passing test run (500 tests)", &old.cost, &new.cost);
    assert!(
        out.starts_with("PASS") && out.contains("500 passed"),
        "{out}"
    );
    assert!(new.cost.bytes * 20 < old.cost.bytes);
}

#[tokio::test]
async fn exploring_six_files_is_one_outline_call_then_one_symbol_call() {
    let dir = project("explore");
    let files = [
        "grep.rs",
        "results.rs",
        "read_text.rs",
        "skills.rs",
        "pack.rs",
        "secrets.rs",
    ];
    let mut old = Run::classic(&dir);
    for f in files {
        old.call("read", json!({"path": format!("src/{f}")})).await;
    }
    let mut new = Run::economy(&dir);
    let paths: Vec<String> = files.iter().map(|f| format!("src/{f}")).collect();
    let shape = new
        .call("read", json!({"paths": paths, "outline": true}))
        .await;
    let body = new
        .call("read", json!({"path": "src/pack.rs", "symbol": "pack"}))
        .await;
    report(
        "explore 6 files, then read one function",
        &old.cost,
        &new.cost,
    );
    assert!(
        shape.contains("## src/grep.rs") && shape.contains("[fn]"),
        "{shape}"
    );
    assert!(body.contains("pub fn pack"), "{body}");
    assert!(new.cost.calls < old.cost.calls);
    assert!(
        new.cost.bytes * 3 < old.cost.bytes,
        "{} vs {}",
        new.cost.bytes,
        old.cost.bytes
    );
}

#[tokio::test]
async fn a_wrong_edit_is_fixed_without_reading_the_file_again() {
    let dir = project("miss");
    // The model remembers the function with the wrong indentation.
    let wrong = "pub fn pack(bytes: &[u8]) -> Result<Vec<u8>, String> {\nzstd::bulk::compress(bytes, LEVEL).map_err(|e| e.to_string())";
    let right_new = "pub fn pack(bytes: &[u8]) -> Result<Vec<u8>, String> {\n    zstd::bulk::compress(bytes, LEVEL).map_err(|e| e.to_string())";
    // Before: the edit fails with a bare "not found", so the file is read, then the edit is made.
    let mut old = Run::classic(&dir);
    let miss = old
        .call(
            "edit",
            json!({"path": "src/pack.rs", "old_string": wrong, "new_string": right_new}),
        )
        .await;
    old.call("read", json!({"path": "src/pack.rs"})).await;
    old.call(
        "edit",
        json!({"path": "src/pack.rs", "old_string": right_new, "new_string": right_new}),
    )
    .await;
    // After: the failure carries the real text, so the next edit is right.
    let mut new = Run::economy(&dir);
    let hint = new
        .call(
            "edit",
            json!({"path": "src/pack.rs", "old_string": wrong, "new_string": right_new}),
        )
        .await;
    new.call(
        "edit",
        json!({"path": "src/pack.rs", "old_string": right_new, "new_string": right_new}),
    )
    .await;
    report("an edit that misses on spacing", &old.cost, &new.cost);
    assert!(
        hint.contains("different spacing") && hint.contains("zstd::bulk::compress"),
        "{hint}"
    );
    assert_eq!(miss, "`old_string` not found");
    assert_eq!(old.cost.calls, 3);
    assert_eq!(new.cost.calls, 2);
}
