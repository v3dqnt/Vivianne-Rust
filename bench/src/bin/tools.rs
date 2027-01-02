//! The agent's tools over an invented project of 2,000 files, each against the plainest way to do the same work.

use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::Instant;
use vivianne_bench::{emit, isolated, ms};
use vivianne_tools::Toolbox;
use vivianne_tools::confinement::SandboxMode;

async fn call(tb: &Toolbox, name: &str, args: &Value) -> (f64, String) {
    let t = Instant::now();
    let r = tb.execute(name, args).await.expect("tool");
    let d = ms(t);
    assert!(!r.is_error, "{name}: {}", r.content);
    (d, r.content)
}
fn sh(dir: &Path, program: &str, args: &[&str]) -> (f64, String) {
    let t = Instant::now();
    let o = Command::new(program)
        .args(args)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    (ms(t), String::from_utf8_lossy(&o.stdout).into_owned())
}
fn git(dir: &Path, args: &[&str]) {
    let mut all = vec![
        "-c",
        "user.name=bench",
        "-c",
        "user.email=bench@localhost",
        "-c",
        "core.autocrlf=false",
    ];
    all.extend(args);
    assert!(
        Command::new("git")
            .args(all)
            .current_dir(dir)
            .output()
            .unwrap()
            .status
            .success(),
        "git {args:?}"
    );
}

#[tokio::main]
async fn main() {
    vivianne_tools::confinement::run_sandbox_helper_if_asked();
    let home = isolated();
    let ws = home.parent().unwrap().join("project");
    for i in 0..2000 {
        let d = ws.join(format!("src/m{:02}", i % 40));
        std::fs::create_dir_all(&d).unwrap();
        let mut body = String::new();
        for l in 0..200 {
            body.push_str(&format!(
                "pub fn item_{i}_{l}(value: usize) -> usize {{ value + {l} }}\n"
            ));
        }
        if i % 40 == 0 {
            body.push_str("// NEEDLE here\n");
        }
        std::fs::write(d.join(format!("f{i}.rs")), body).unwrap();
    }
    git(&ws, &["init", "-q"]);
    git(&ws, &["add", "-A"]);
    git(&ws, &["commit", "-qm", "seed"]);
    for i in 0..20 {
        std::fs::write(ws.join(format!("new{i}.txt")), "x").unwrap();
    }
    let tb = Toolbox::coding(&ws);
    let rg = Command::new("rg").arg("--version").output().is_ok();
    let corpus = "2000 files x 200 lines, ~22 MB";

    // read
    let file = ws.join("src/m01/f1.rs");
    let size = format!("{} bytes", std::fs::metadata(&file).unwrap().len());
    let (mut a, mut f) = (vec![], vec![]);
    for _ in 0..200 {
        a.push(call(&tb, "read", &json!({"path": "src/m01/f1.rs"})).await.0);
        let t = Instant::now();
        std::hint::black_box(std::fs::read_to_string(&file).unwrap());
        f.push(ms(t));
    }
    emit(
        "tools",
        "read file",
        &size,
        &a,
        Some(&f),
        "warm cache; floor = fs::read_to_string (no line numbers, no secret masking)",
    );

    // edit: flip one line back and forth, after a pause so the seeding writes have settled
    std::thread::sleep(std::time::Duration::from_secs(2));
    let (mut a, mut f) = (vec![], vec![]);
    let copy = ws.parent().unwrap().join("floor.rs");
    std::fs::copy(&file, &copy).unwrap();
    call(&tb, "read", &json!({"path": "src/m01/f1.rs"})).await;
    let (x, y) = (
        "item_1_100(value: usize) -> usize { value + 100 }",
        "item_1_100(value: usize) -> usize { value + 101 }",
    );
    for i in 0..100 {
        let (old, new) = if i % 2 == 0 { (x, y) } else { (y, x) };
        a.push(
            call(
                &tb,
                "edit",
                &json!({"path": "src/m01/f1.rs", "old_string": old, "new_string": new}),
            )
            .await
            .0,
        );
        let t = Instant::now();
        let text = std::fs::read_to_string(&copy)
            .unwrap()
            .replacen(old, new, 1);
        let tmp = copy.with_extension("tmp");
        let mut h = std::fs::File::create(&tmp).unwrap();
        std::io::Write::write_all(&mut h, text.as_bytes()).unwrap();
        h.sync_all().unwrap();
        drop(h);
        std::fs::rename(&tmp, &copy).unwrap();
        f.push(ms(t));
    }
    emit(
        "tools",
        "edit file",
        &size,
        &a,
        Some(&f),
        "no verify command; no language server started by the harness; floor = read, replace, temp + fsync + rename",
    );

    // grep
    let (mut a, mut f, mut hits, mut rg_hits) = (vec![], vec![], 0, 0);
    for _ in 0..12 {
        let (d, out) = call(&tb, "grep", &json!({"pattern": "NEEDLE"})).await;
        a.push(d);
        hits = out.lines().filter(|l| l.contains("// NEEDLE")).count();
        if rg {
            let (d, out) = sh(&ws, "rg", &["-n", "NEEDLE"]);
            f.push(d);
            rg_hits = out.lines().count();
        }
    }
    assert_eq!(hits, 50);
    assert!(!rg || rg_hits == hits);
    emit(
        "tools",
        "grep (rare match, full scan)",
        corpus,
        &a,
        rg.then_some(f.as_slice()),
        "floor = rg including its process start; warm cache",
    );

    // glob
    let mut a = vec![];
    for _ in 0..12 {
        a.push(
            call(&tb, "glob", &json!({"pattern": "**/f199*.rs"}))
                .await
                .0,
        );
    }
    emit(
        "tools",
        "glob",
        corpus,
        &a,
        None,
        "no like-for-like floor: rg's time is mostly its process start",
    );

    // git status
    let (mut a, mut f) = (vec![], vec![]);
    let wss = ws.to_string_lossy().into_owned();
    for _ in 0..12 {
        let t = Instant::now();
        let s = vivianne_tools::git::summary(&wss).await;
        a.push(ms(t));
        assert!(s.is_some());
        f.push(sh(&ws, "git", &["status", "--porcelain=v2", "--branch"]).0);
    }
    emit(
        "tools",
        "git status summary (tools::git::summary, used by the UI)",
        "2000 tracked + 20 untracked",
        &a,
        Some(&f),
        "floor = one bare git status --porcelain=v2 --branch",
    );

    // shell
    let (mut a, mut f, mut exe) = (vec![], vec![], vec![]);
    let noop = std::env::current_exe()
        .unwrap()
        .with_file_name(format!("noop{}", std::env::consts::EXE_SUFFIX));
    for _ in 0..9 {
        a.push(call(&tb, "shell", &json!({"command": "echo hi"})).await.0);
        f.push(sh(&ws, SHELL, ECHO).0);
        exe.push(sh(&ws, noop.to_str().unwrap(), &[]).0);
    }
    emit(
        "tools",
        "shell echo (PowerShell)",
        "-",
        &a,
        Some(&f),
        "floor = the same shell started with std",
    );
    emit(
        "tools",
        "bare process spawn (reference)",
        "-",
        &exe,
        None,
        "an empty Rust program",
    );
    emit(
        "tools",
        "shell echo vs bare process",
        "-",
        &a,
        Some(&exe),
        "what a command costs over starting any program",
    );
    let kept = kept_open(home.parent().unwrap(), 100);
    emit(
        "tools",
        "shell echo in a kept-open shell (prototype, no sandbox)",
        "-",
        &kept,
        None,
        "the floor: one shell started once",
    );
    let (mut a, mut g) = (vec![], vec![]);
    for _ in 0..9 {
        a.push(
            call(&tb, "shell", &json!({"command": "git --version"}))
                .await
                .0,
        );
        g.push(sh(&ws, "git", &["--version"]).0);
    }
    emit(
        "tools",
        "shell git --version",
        "-",
        &a,
        Some(&g),
        "floor = starting git with no shell",
    );

    // sandboxed
    for (mode, label) in [
        (SandboxMode::ReadOnly, "read-only"),
        (SandboxMode::WorkspaceWrite, "workspace-write"),
    ] {
        if !vivianne_tools::confinement::enforceable() {
            eprintln!("sandbox not enforceable here");
            break;
        }
        tb.confinement().set(mode);
        let first = tb
            .execute("shell", &json!({"command": "echo hi"}))
            .await
            .unwrap();
        if first.is_error {
            eprintln!("sandbox {label} failed: {}", first.content);
            continue;
        }
        let mut a = vec![];
        for _ in 0..6 {
            a.push(call(&tb, "shell", &json!({"command": "echo hi"})).await.0);
        }
        emit(
            "tools",
            &format!("sandboxed shell echo ({label})"),
            "2000-file workspace",
            &a,
            Some(&f),
            "floor = the unconfined shell",
        );
    }
}

#[cfg(windows)]
const SHELL: &str = "powershell";
#[cfg(windows)]
const ECHO: &[&str] = &["-NoProfile", "-NonInteractive", "-Command", "echo hi"];
#[cfg(not(windows))]
const SHELL: &str = "sh";
#[cfg(not(windows))]
const ECHO: &[&str] = &["-c", "echo hi"];

/// A shell that runs each line it is sent and answers with the output and an end marker.
#[cfg(windows)]
const LOOP: &str = "$in=[Console]::In; $out=[Console]::Out
while($null -ne ($l=$in.ReadLine())){ $r=(& ([scriptblock]::Create($l)) | Out-String); $out.Write($r); $out.WriteLine('END'); $out.Flush() }
";
#[cfg(not(windows))]
const LOOP: &str = "while read -r l; do eval \"$l\"; echo END; done
";

/// `echo hi` written to one shell that stays open, timed until its end marker comes back.
fn kept_open(dir: &Path, n: usize) -> Vec<f64> {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let script = dir.join(if cfg!(windows) { "loop.ps1" } else { "loop.sh" });
    std::fs::write(&script, LOOP).unwrap();
    let args: &[&str] = if cfg!(windows) {
        &["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]
    } else {
        &[]
    };
    let mut child = Command::new(SHELL)
        .args(args)
        .arg(&script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut out = vec![];
    // The first two are not counted: the shell is still starting.
    for i in 0..n + 2 {
        let t = Instant::now();
        input.write_all(b"echo hi\n").unwrap();
        input.flush().unwrap();
        while lines.next().expect("the shell ended").unwrap().trim() != "END" {}
        if i >= 2 {
            out.push(ms(t));
        }
    }
    drop(input);
    child.wait().unwrap();
    out
}
