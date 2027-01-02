//! The shell tool's pre-started PowerShell, against real processes: what a spare may carry, when it must not be used,
//! and that it is gone when retired. In a process of its own, since the sandbox helper is named once for the program
//! and the tests here change the environment, so they run one at a time.
#![cfg(windows)]
#![allow(
    unsafe_code,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::pedantic
)] // tests assert by panicking

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tokio::sync::{Mutex, MutexGuard};
use vivianne_sandbox::policy::Mode;
use vivianne_tools::confinement::Confinement;
use vivianne_tools::jobs::{Jobs, Limits};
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

async fn run_with(shell: &Shell, args: Value) -> ToolResult {
    shell.execute(&args, "").await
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

fn alive(pid: u32) -> bool {
    let out = std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .any(|w| w == pid.to_string())
}

fn kill(pid: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .output();
}

async fn gone(pid: u32) -> bool {
    for _ in 0..80 {
        if !alive(pid) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    false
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

fn pid_line(pid: u32) -> String {
    format!("pid={pid}")
}

fn temp_runner_folders() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| {
            n.starts_with("viv-sbx-")
                && !n.starts_with("viv-sbx-test")
                && !n.starts_with("viv-sbx-spare")
        })
        .collect();
    names.sort();
    names
}

/// Sets a variable for one test and puts it back.
struct Var(&'static str);

impl Var {
    fn set(name: &'static str, value: &str) -> Self {
        // SAFETY: the tests here run one at a time, and nothing else in this program reads the environment meanwhile.
        unsafe { std::env::set_var(name, value) };
        Self(name)
    }
}

impl Drop for Var {
    fn drop(&mut self) {
        // SAFETY: as in `set`.
        unsafe { std::env::remove_var(self.0) };
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_a_call_leaves_reaches_the_next_and_two_shells_never_share_a_process() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let (ws, other) = (scratch.ws(), scratch.ws().join("sub"));
    let (a, b) = (plain(&ws), plain(&other));
    run(&a, "echo first").await;
    run(&b, "echo first").await;
    let (pa, pb) = (wait_spare(&a).await, wait_spare(&b).await);
    assert_ne!(pa, pb, "two shells share a process");
    let left = run(
        &a,
        "$leak=1; function leaked {1}; $env:LEAKED='x'; Set-Location ..; echo \"pid=$PID\"",
    )
    .await;
    assert!(left.content.contains(&pid_line(pa)), "{}", left.content);
    let pa2 = wait_spare(&a).await;
    assert_ne!(pa2, pa);
    assert_eq!(
        wait_spare(&b).await,
        pb,
        "another shell's call took this shell's spare"
    );
    let next = run(&a, "echo \"pid=$PID v=[$leak] f=$($null -ne (Get-Command leaked -ErrorAction SilentlyContinue)) e=[$env:LEAKED] d=$((Get-Location).Path)\"").await;
    let want = format!("{} v=[] f=False e=[] d={}", pid_line(pa2), ws.display());
    assert!(
        next.content.to_lowercase().contains(&want.to_lowercase()),
        "{}",
        next.content
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_started_before_a_folder_was_made_or_replaced_is_not_used_for_it() {
    let _turn = begin().await;
    let write = "echo \"age=$([int]((Get-Date)-(Get-Process -Id $PID).StartTime).TotalSeconds)\"; Set-Content -LiteralPath .git/x.txt y";
    // Made while the spare waits.
    let scratch = Scratch::new();
    let (shell, _) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    run(&shell, "echo first").await;
    let _spare = wait_spare(&shell).await;
    settle().await;
    std::fs::create_dir(scratch.ws().join(".git")).unwrap();
    let out = run(&shell, write).await;
    assert!(!aged(&out), "the old spare ran it: {}", out.content);
    assert!(
        !scratch.ws().join(".git").join("x.txt").exists(),
        "written into .git: {}",
        out.content
    );
    drop(shell);
    // Deleted and made again at once, so only its identity differs.
    let scratch = Scratch::new();
    let git = scratch.ws().join(".git");
    std::fs::create_dir(&git).unwrap();
    let (shell, _) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    run(&shell, "echo first").await;
    let _spare = wait_spare(&shell).await;
    settle().await;
    std::fs::remove_dir_all(&git).unwrap();
    std::fs::create_dir(&git).unwrap();
    let out = run(&shell, write).await;
    assert!(!aged(&out), "the old spare ran it: {}", out.content);
    assert!(
        !git.join("x.txt").exists(),
        "written into .git: {}",
        out.content
    );
    // Left alone, the spare is used, and .git is still closed to it.
    let _spare = wait_spare(&shell).await;
    settle().await;
    let out = run(&shell, write).await;
    assert!(aged(&out), "{}", out.content);
    assert!(
        !git.join("x.txt").exists(),
        "written into .git: {}",
        out.content
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_approved_full_access_call_leaves_the_standing_sandbox_in_place() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let (shell, _) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    run(&shell, "echo first").await;
    let spare = wait_spare(&shell).await;
    settle().await;
    let (first, second) = (
        scratch.outside().join("a.txt"),
        scratch.outside().join("b.txt"),
    );
    let wider = run_with(
        &shell,
        json!({"command": format!("Set-Content -LiteralPath '{}' x", first.display()), "sandbox_permissions": "danger-full-access", "justification": "test"}),
    )
    .await;
    assert!(
        first.exists(),
        "the approved call could not write: {}",
        wider.content
    );
    let _spare = if alive(spare) {
        wait_spare(&shell).await
    } else {
        spare
    };
    let out = run(
        &shell,
        &format!(
            "echo \"age=$([int]((Get-Date)-(Get-Process -Id $PID).StartTime).TotalSeconds)\"; Set-Content -LiteralPath '{}' x",
            second.display()
        ),
    )
    .await;
    assert!(aged(&out), "{}", out.content);
    assert!(
        !second.exists(),
        "a later standing call wrote outside the project: {}",
        out.content
    );
    assert!(
        out.content.to_lowercase().contains("denied"),
        "{}",
        out.content
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_to_read_only_while_a_spare_waits_denies_the_next_write() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let (shell, standing) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    run(&shell, "echo first").await;
    let _spare = wait_spare(&shell).await;
    settle().await;
    standing.set(Mode::ReadOnly);
    let out = run(
        &shell,
        "echo \"age=$([int]((Get-Date)-(Get-Process -Id $PID).StartTime).TotalSeconds)\"; Set-Content -LiteralPath w.txt x",
    )
    .await;
    assert!(!aged(&out), "{}", out.content);
    assert!(
        !scratch.ws().join("w.txt").exists(),
        "wrote under read-only: {}",
        out.content
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn environment_changes_are_seen_and_secret_names_stay_absent() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let shell = plain(&scratch.ws());
    run(&shell, "echo first").await;
    let spare = wait_spare(&shell).await;
    let secret = Var::set("SPARE_TEST_TOKEN", "s3cret");
    let out = run(&shell, "echo \"pid=$PID t=[$env:SPARE_TEST_TOKEN]\"").await;
    assert!(
        out.content.contains(&format!("{} t=[]", pid_line(spare))),
        "{}",
        out.content
    );
    drop(secret);
    let spare = wait_spare(&shell).await;
    let _seen = Var::set("SPARE_TEST_SEEN", "1");
    let out = run(&shell, "echo \"pid=$PID s=[$env:SPARE_TEST_SEEN]\"").await;
    assert!(
        out.content.contains("s=[1]") && !out.content.contains(&pid_line(spare)),
        "{}",
        out.content
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_folder_applies_to_powershell_dotnet_and_programs_and_the_project_can_be_renamed() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let (shell, _) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    run(&shell, "echo first").await;
    let _spare = wait_spare(&shell).await;
    settle().await;
    let moved = scratch.0.join("moved");
    std::fs::rename(scratch.ws(), &moved).expect("a waiting spare holds the project folder");
    std::fs::rename(&moved, scratch.ws()).unwrap();
    let out = run_with(
        &shell,
        json!({"command": "echo \"age=$([int]((Get-Date)-(Get-Process -Id $PID).StartTime).TotalSeconds)\"; echo \"ps=$((Get-Location).Path)\"; echo \"net=$([Environment]::CurrentDirectory)\"; echo \"child=$(cmd /c cd)\"", "cwd": "sub"}),
    )
    .await;
    let sub = scratch
        .ws()
        .join("sub")
        .display()
        .to_string()
        .to_lowercase();
    let text = out.content.to_lowercase();
    for key in ["ps", "net", "child"] {
        assert!(
            text.contains(&format!("{key}={sub}")),
            "{key}: {}",
            out.content
        );
    }
    assert!(aged(&out), "{}", out.content);
}

#[tokio::test(flavor = "multi_thread")]
async fn timeout_and_cancel_end_the_grandchild_but_not_the_next_spare_or_another_job() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let ws = scratch.ws();
    let jobs = Jobs::default();
    let shell = Shell::new(Workspace::new(&ws)).with_jobs(jobs).with_spare();
    run(&shell, "echo first").await;
    wait_spare(&shell).await;
    let started = run_with(
        &shell,
        json!({"command": "Set-Content j.txt $PID; Start-Sleep 120", "run_in_background": true}),
    )
    .await;
    assert!(
        started.content.contains("started background job"),
        "{}",
        started.content
    );
    wait_spare(&shell).await;
    let hang = json!({"command": "$p=Start-Process -PassThru -WindowStyle Hidden ping -ArgumentList '-n','120','127.0.0.1'; Set-Content gc.txt $p.Id; Set-Content me.txt $PID; Start-Sleep 120"});
    assert!(
        tokio::time::timeout(Duration::from_secs(4), shell.execute(&hang, ""))
            .await
            .is_err()
    );
    let read = |name: &str| {
        std::fs::read_to_string(ws.join(name))
            .unwrap()
            .trim()
            .parse::<u32>()
            .unwrap()
    };
    let (job, grandchild, me) = (read("j.txt"), read("gc.txt"), read("me.txt"));
    assert!(
        gone(grandchild).await && gone(me).await,
        "the cancelled call left its processes"
    );
    assert!(alive(job), "the cancelled call killed another job");
    assert!(run(&shell, "echo after").await.content.contains("after"));
    let next = wait_spare(&shell).await;
    assert!(alive(next) && alive(job));
    kill(job);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dead_spare_runs_the_call_once_cold_and_one_killed_after_the_command_started_is_not_rerun()
 {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let ws = scratch.ws();
    let shell = plain(&ws);
    run(&shell, "echo first").await;
    let spare = wait_spare(&shell).await;
    kill(spare);
    assert!(gone(spare).await);
    let out = run(&shell, "Add-Content once.txt x; echo \"pid=$PID\"").await;
    assert!(
        out.content.starts_with("exit 0") && !out.content.contains(&pid_line(spare)),
        "{}",
        out.content
    );
    assert_eq!(
        std::fs::read_to_string(ws.join("once.txt"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    let spare = wait_spare(&shell).await;
    let call = run(&shell, "Add-Content killed.txt x; Start-Sleep 60");
    let killer = async {
        while !ws.join("killed.txt").exists() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        kill(spare);
    };
    let (out, ()) = tokio::join!(call, killer);
    assert!(!out.content.starts_with("exit 0"), "{}", out.content);
    assert!(
        out.content.contains("partly run"),
        "no warning: {}",
        out.content
    );
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(
        std::fs::read_to_string(ws.join("killed.txt"))
            .unwrap()
            .lines()
            .count(),
        1,
        "the command ran again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn retiring_leaves_no_runner_temp_folder_an_idle_spare_goes_and_a_program_holds_at_most_four()
{
    let _turn = begin().await;
    let before = temp_runner_folders();
    let scratch = Scratch::new();
    let (shell, _) = confined(&scratch.ws(), Mode::WorkspaceWrite);
    run(&shell, "echo first").await;
    wait_spare(&shell).await;
    assert_ne!(
        temp_runner_folders(),
        before,
        "a waiting confined spare has its private folder"
    );
    drop(shell);
    for _ in 0..80 {
        if temp_runner_folders() == before {
            break;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    assert_eq!(
        temp_runner_folders(),
        before,
        "retiring left a folder behind"
    );
    let idle = Shell::new(Workspace::new(&scratch.ws())).with_spare_idle(Duration::from_secs(2));
    run(&idle, "echo first").await;
    let spare = wait_spare(&idle).await;
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(idle.spare_pid(), None);
    assert!(gone(spare).await);
    let shells: Vec<Shell> = (0..6).map(|_| plain(&scratch.ws())).collect();
    for shell in &shells {
        run(shell, "echo first").await;
    }
    tokio::time::sleep(Duration::from_secs(8)).await;
    let waiting = shells.iter().filter(|s| s.spare_pid().is_some()).count();
    assert!((1..=4).contains(&waiting), "{waiting} spares");
    assert_eq!(Shell::new(Workspace::new(&scratch.ws())).spare_pid(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_background_call_the_registry_refuses_has_not_run() {
    let _turn = begin().await;
    let scratch = Scratch::new();
    let ws = scratch.ws();
    let jobs = Jobs::new(Limits {
        max_active_per_owner: 1,
        ..Limits::default()
    });
    let shell = Shell::new(Workspace::new(&ws)).with_jobs(jobs).with_spare();
    run(&shell, "echo first").await;
    wait_spare(&shell).await;
    let held = run_with(
        &shell,
        json!({"command": "Set-Content j.txt $PID; Start-Sleep 120", "run_in_background": true}),
    )
    .await;
    assert!(
        held.content.contains("started background job"),
        "{}",
        held.content
    );
    let spare = wait_spare(&shell).await;
    let refused = run_with(
        &shell,
        json!({"command": "Add-Content ran.txt x", "run_in_background": true}),
    )
    .await;
    assert!(
        refused.is_error && refused.content.contains("limit"),
        "{}",
        refused.content
    );
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(
        !ws.join("ran.txt").exists(),
        "the refused command ran in the spare"
    );
    assert!(
        gone(spare).await,
        "the spare set aside for the refused call was left running"
    );
    kill(
        std::fs::read_to_string(ws.join("j.txt"))
            .unwrap()
            .trim()
            .parse()
            .unwrap(),
    );
}
