//! Handing a command to a spare: what is sent, and that nothing is ever sent twice.
#![cfg(windows)]

use super::*;

fn waiting_process() -> Launched {
    let mut spec = Spec::new(
        [
            "powershell",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Start-Sleep 60",
        ],
        std::env::temp_dir(),
    );
    spec.stdin = Input::Pipe;
    launch(&spec).expect("launch")
}

fn reserved(launched: Launched, command: &str) -> Reserved {
    Reserved::new(
        launched,
        Permit::take().expect("permit"),
        &std::env::temp_dir(),
        command,
    )
}

fn kill(pid: u32) {
    let _ = std::process::Command::new("taskkill")
        .args(["/F", "/T", "/PID", &pid.to_string()])
        .output();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_that_fails_part_way_through_the_payload_is_lost_and_nothing_is_retried() {
    let launched = waiting_process();
    let pid = launched.pid().expect("pid");
    // Far more than a pipe holds, so the write is still going when the process is killed.
    let sending = tokio::spawn(reserved(launched, &"a".repeat(8 << 20)).send());
    tokio::time::sleep(std::time::Duration::from_millis(800)).await;
    kill(pid);
    let sent = tokio::time::timeout(std::time::Duration::from_secs(30), sending)
        .await
        .expect("the send ended")
        .expect("joined");
    match sent {
        Sent::Lost(why) => assert!(why.contains("not run again"), "{why}"),
        Sent::Running(_) => panic!("reported as running"),
        Sent::Unused => {
            panic!("part of the payload had gone, so it must not be reported as unused")
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_process_that_was_already_gone_is_unused_so_the_call_runs_cold() {
    let mut launched = waiting_process();
    kill(launched.pid().expect("pid"));
    for _ in 0..80 {
        if launched.has_exited() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(matches!(
        reserved(launched, "echo hi").send().await,
        Sent::Unused
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reserved_spare_that_is_never_sent_anything_is_retired() {
    let launched = waiting_process();
    let pid = launched.pid().expect("pid");
    drop(reserved(launched, "echo hi"));
    let alive = || {
        let out = std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .expect("tasklist");
        String::from_utf8_lossy(&out.stdout)
            .split_whitespace()
            .any(|w| w == pid.to_string())
    };
    for _ in 0..80 {
        if !alive() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    }
    panic!("the process is still there");
}
