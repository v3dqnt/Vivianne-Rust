//! The shell tool's pre-started PowerShell when the sandbox changes between setting it aside and sending it the command.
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

/// A spare has been running for a while when it is used; a shell started for the call has not. (A confined spare's
/// process id is its runner's, so the age of the shell is what tells.)
fn aged(out: &ToolResult) -> bool {
    let at = out
        .content
        .find("age=")
        .expect("the command reports its age")
        + 4;
    let digits: String = out.content[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<u32>().unwrap() >= 2
}

async fn settle() {
    tokio::time::sleep(Duration::from_secs(3)).await;
}

const AGE: &str = "echo \"age=$([int]((Get-Date)-(Get-Process -Id $PID).StartTime).TotalSeconds)\"";

async fn call_while(
    shell: Shell,
    command: &str,
    meanwhile: impl FnOnce(),
) -> (ToolResult, std::sync::Arc<Shell>) {
    let shell = std::sync::Arc::new(shell);
    let (held, command) = (std::sync::Arc::clone(&shell), command.to_owned());
    let call = tokio::spawn(async move { run(&held, &command).await });
    // The spare is set aside and waiting out the gap; this is the part in which things change.
    tokio::time::sleep(Duration::from_secs(1)).await;
    meanwhile();
    (call.await.unwrap(), shell)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_folder_made_after_the_spare_was_set_aside_and_before_it_was_sent_the_command_is_closed_to_it()
 {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let (shell, _) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    let shell = shell.with_spare_gap(Duration::from_secs(3));
    run(&shell, "echo first").await;
    wait_spare(&shell).await;
    settle().await;
    let ws = scratch.ws();
    let (out, _) = call_while(
        shell,
        &format!("{AGE}; Set-Content -LiteralPath .git/x.txt y"),
        || {
            std::fs::create_dir(ws.join(".git")).unwrap();
        },
    )
    .await;
    assert!(!aged(&out), "the old spare ran it: {}", out.content);
    let wrote = |dir: &str| ws.join(dir).join("x.txt").exists();
    assert!(
        !wrote(".git") && !wrote(".git.blocked-by-sandbox"),
        "written into .git: {}",
        out.content
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mode_switched_after_the_spare_was_set_aside_and_before_it_was_sent_the_command_applies()
{
    let _turn = begin().await;
    let scratch = Scratch::new();
    let (shell, standing) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    let shell = shell.with_spare_gap(Duration::from_secs(3));
    run(&shell, "echo first").await;
    wait_spare(&shell).await;
    settle().await;
    let (out, shell) = call_while(
        shell,
        &format!("{AGE}; Set-Content -LiteralPath w.txt x"),
        || {
            standing.set(Mode::ReadOnly);
        },
    )
    .await;
    assert!(!aged(&out), "the old spare ran it: {}", out.content);
    // The call already under way keeps the mode it began with; the next one is read-only.
    run(&shell, "Set-Content -LiteralPath w2.txt x").await;
    assert!(
        !scratch.ws().join("w2.txt").exists(),
        "wrote under read-only"
    );
}
