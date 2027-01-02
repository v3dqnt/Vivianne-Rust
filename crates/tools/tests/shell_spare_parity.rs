//! The shell tool's pre-started PowerShell answers as a cold one does, and how much faster it is (by hand).
#![cfg(windows)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // tests assert by panicking
#![allow(dead_code)] // helpers shared by copy with shell_spare.rs; each file uses some

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::sync::{Mutex, MutexGuard};
use vivianne_sandbox::policy::Mode;
use vivianne_tools::confinement::Confinement;
use vivianne_tools::jobs::Jobs;
use vivianne_tools::{Shell, Tool, ToolResult, Workspace};

static SERIAL: Mutex<()> = Mutex::const_new(());

/// Takes the turn, names the sandbox helper, and waits for spares left by an earlier test to go.
async fn begin() -> MutexGuard<'static, ()> {
    static NAMED: Once = Once::new();
    let turn = SERIAL.lock().await;
    NAMED.call_once(|| {
        let beside = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("viv-sandbox-run.exe");
        if !beside.is_file() {
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let built = std::process::Command::new(cargo)
                .args([
                    "build",
                    "-p",
                    "vivianne-sandbox",
                    "--bin",
                    "viv-sandbox-run",
                ])
                .status()
                .unwrap();
            assert!(built.success());
        }
        assert!(vivianne_tools::confinement::use_sandbox_helper(beside));
    });
    tokio::time::sleep(Duration::from_secs(4)).await;
    turn
}

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("viv-spare-test-{nanos:x}"));
        std::fs::create_dir_all(root.join("ws").join("sub")).unwrap();
        std::fs::create_dir_all(root.join("outside")).unwrap();
        Self(root)
    }
    fn ws(&self) -> PathBuf {
        self.0.join("ws")
    }
    fn outside(&self) -> PathBuf {
        self.0.join("outside")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn plain(ws: &Path) -> Shell {
    Shell::new(Workspace::new(ws)).with_spare()
}

fn confined(ws: &Path, mode: Mode) -> (Shell, Confinement) {
    let standing = Confinement::default();
    standing.set(mode);
    (
        Shell::new(Workspace::new(ws))
            .confined(standing.clone())
            .with_spare(),
        standing,
    )
}

async fn run(shell: &Shell, command: &str) -> ToolResult {
    shell.execute(&json!({"command": command}), "").await
}

/// Waits for the next spare to be ready and gives its process id.
async fn wait_spare(shell: &Shell) -> u32 {
    let until = Instant::now() + Duration::from_secs(40);
    loop {
        if let Some(pid) = shell.spare_pid() {
            return pid;
        }
        assert!(Instant::now() < until, "no spare became ready");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// What the model is shown, without the part that differs from run to run.
fn shown(result: &ToolResult) -> String {
    let text = result.content.replace("\r\n", "\n");
    let spill = regex::Regex::new(r"full output: [^\]]*").unwrap();
    spill.replace_all(&text, "full output: <file>").into_owned()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_and_a_cold_shell_answer_alike() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let ws = scratch.ws();
    let keep = |dir: &str| {
        let jobs = Jobs::default();
        jobs.keep_output_in(scratch.0.join(dir));
        jobs
    };
    let cold = Shell::new(Workspace::new(&ws)).with_jobs(keep("cold"));
    let warm = Shell::new(Workspace::new(&ws))
        .with_jobs(keep("warm"))
        .with_spare();
    let commands = [
        "exit 7",
        "cmd /c exit 3",
        "cmd /c exit 3; echo after",
        "Get-Item nothing-here",
        "throw 'boom'",
        "echo hi # a trailing comment",
        "@'\nline one\nline two\n'@",
        "[pscustomobject]@{a=1;b='x'}, [pscustomobject]@{a=2;b='yy'} | Format-Table",
        "1..6000 | ForEach-Object { 'line {0:d6} some padding to make this long' -f $_ }",
        "Write-Host out; [Console]::Error.WriteLine('err')",
    ];
    run(&warm, "echo prime").await;
    let waiting = wait_spare(&warm).await;
    let used = run(&warm, "echo \"pid=$PID\"").await;
    assert!(
        used.content.contains(&format!("pid={waiting}")),
        "the spare was not used: {}",
        used.content
    );
    for command in commands {
        let spare = wait_spare(&warm).await;
        let (a, b) = (run(&cold, command).await, run(&warm, command).await);
        assert_eq!(
            a.details.as_ref().map(|d| d["exit_code"].clone()),
            b.details.as_ref().map(|d| d["exit_code"].clone()),
            "{command}"
        );
        assert_eq!(a.is_error, b.is_error, "{command}");
        assert_eq!(shown(&a), shown(&b), "{command} (spare {spare})");
    }
    // A command that does not parse: the same exit code, and a parse error said either way.
    wait_spare(&warm).await;
    let (a, b) = (run(&cold, "1 +").await, run(&warm, "1 +").await);
    assert!(
        a.content.starts_with("exit 1") && b.content.starts_with("exit 1"),
        "{} / {}",
        a.content,
        b.content
    );
    assert!(
        a.content.contains("ParserError") && b.content.contains("ParserError"),
        "{} / {}",
        a.content,
        b.content
    );
    // These run cold, so they behave as they always did.
    for command in ["return 5", "echo $input", "Write-Error oops"] {
        let (a, b) = (run(&cold, command).await, run(&warm, command).await);
        assert_eq!(shown(&a), shown(&b), "{command}");
    }
}

/// Run by hand: `cargo test -p vivianne-tools --test shell_spare -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore = "a measurement, run by hand"]
async fn first_call_and_spare_call_medians() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    for mode in [Mode::DangerFullAccess, Mode::WorkspaceWrite] {
        let (spare, _) = confined(&scratch.ws(), mode);
        let cold = {
            let standing = Confinement::default();
            standing.set(mode);
            Shell::new(Workspace::new(&scratch.ws())).confined(standing)
        };
        run(&spare, "echo prime").await;
        let (mut first, mut second) = (Vec::new(), Vec::new());
        for _ in 0..15 {
            let t = Instant::now();
            run(&cold, "echo hello").await;
            first.push(t.elapsed().as_secs_f64() * 1e3);
            wait_spare(&spare).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            let t = Instant::now();
            let out = run(&spare, "echo hello").await;
            second.push(t.elapsed().as_secs_f64() * 1e3);
            assert!(out.content.contains("hello"));
        }
        let median = |v: &mut Vec<f64>| {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        };
        println!(
            "{mode:?}: first call {:.0} ms, spare call {:.0} ms (medians of 15)",
            median(&mut first),
            median(&mut second)
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn text_that_is_not_ascii_is_exact_in_every_sandbox_mode_and_exit_codes_survive() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let text = "caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{2713}";
    for mode in [Mode::WorkspaceWrite, Mode::ReadOnly] {
        let (shell, _) = confined(&scratch.ws(), mode);
        for _ in 0..2 {
            let out = run(&shell, &format!("echo '{text}'")).await;
            assert!(out.content.contains(text), "{mode:?}: {}", out.content);
            let out = run(&shell, "exit 7").await;
            assert!(
                out.content.starts_with("exit 7"),
                "{mode:?}: {}",
                out.content
            );
            let out = run(&shell, "Get-Item nowhere-at-all").await;
            assert!(
                out.content.starts_with("exit 1"),
                "{mode:?}: {}",
                out.content
            );
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}
