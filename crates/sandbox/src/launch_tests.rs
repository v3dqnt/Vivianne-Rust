//! Starting a process now and attaching to it later.

use std::time::{Duration, Instant};

use super::*;

fn shell(script: &str) -> Spec {
    let argv: Vec<&str> = if cfg!(windows) {
        vec![
            "powershell",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ]
    } else {
        vec!["sh", "-c", script]
    };
    let mut spec = Spec::new(argv, std::env::temp_dir());
    spec.stdin = Input::Pipe;
    spec.stdout = Output::Collect {
        max_bytes: 4096,
        spill: None,
    };
    spec.stderr = Output::Pipe;
    spec.grace = Duration::from_millis(300);
    spec
}

fn read_a_line_then_say(word: &str) -> String {
    if cfg!(windows) {
        format!("[void][Console]::In.ReadLine(); echo {word}")
    } else {
        format!("read line; echo {word}")
    }
}

fn sleep_script() -> &'static str {
    if cfg!(windows) {
        "Start-Sleep -Seconds 60"
    } else {
        "sleep 60"
    }
}

#[tokio::test]
async fn a_process_attached_later_reports_what_it_did_in_between() {
    let spec = shell(&read_a_line_then_say("later"));
    let mut launched = launch(&spec).expect("launch");
    assert!(!launched.has_exited());
    let mut input = launched.stdin.take().expect("stdin");
    input.write_all(b"go\n").await.expect("write");
    drop(input);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let mut handle = launched.attach(spec);
    assert!(handle.wait_for_exit(Duration::from_secs(30)).await);
    let (out, _) = handle.collected();
    assert!(out.expect("collected").text.contains("later"));
}

#[tokio::test]
async fn spawn_is_launch_and_attach() {
    let mut spec = shell("echo both");
    spec.stdin = Input::Ignore;
    let mut handle = spawn(spec).expect("spawn");
    assert!(handle.wait_for_exit(Duration::from_secs(30)).await);
    assert_eq!(handle.done().await.exit_code, Some(0));
    assert!(handle.collected().0.expect("out").text.contains("both"));
}

#[tokio::test]
async fn retiring_closes_its_input_and_lets_it_finish() {
    let launched = launch(&shell(&read_a_line_then_say("never"))).expect("launch");
    let started = Instant::now();
    launched.retire(Duration::from_secs(20)).await;
    assert!(
        started.elapsed() < Duration::from_secs(15),
        "it ended on its own"
    );
}

#[tokio::test]
async fn retiring_kills_what_does_not_finish_within_the_grace_period() {
    let launched = launch(&shell(sleep_script())).expect("launch");
    let started = Instant::now();
    launched.retire(Duration::from_millis(300)).await;
    assert!(started.elapsed() < Duration::from_secs(20));
}

#[tokio::test]
async fn a_launch_without_a_program_or_folder_is_refused() {
    let mut spec = shell("x");
    spec.argv.clear();
    assert!(matches!(launch(&spec), Err(SpawnError::Empty)));
    let mut spec = shell("x");
    spec.cwd = std::env::temp_dir().join("viv-no-such-folder-launch");
    assert!(matches!(launch(&spec), Err(SpawnError::NotAFolder(_))));
}
