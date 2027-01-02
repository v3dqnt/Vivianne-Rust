//! Two things a call asks of `shell` that must be kept to the letter: a short timeout, and text that is not ASCII.
#![cfg(windows)]

use serde_json::json;

use super::super::{Shell, Workspace};
use crate::builtin::Tool;
use crate::jobs::Jobs;

const TEXT: &str = "caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{2713}";

#[tokio::test]
async fn a_one_second_timeout_is_one_second_not_five() {
    let shell = Shell::new(Workspace::new(&std::env::temp_dir())).with_jobs(Jobs::default());
    let started = std::time::Instant::now();
    let out = shell
        .execute(
            &json!({"command": "Start-Sleep -Seconds 4; echo done", "timeout_secs": 1}),
            "",
        )
        .await;
    assert!(
        !out.content.contains("done") && out.content.contains("moved to background"),
        "{}",
        out.content
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(3));
}

#[tokio::test]
async fn text_that_is_not_ascii_comes_back_exact_cold_and_from_a_spare() {
    let command = json!({"command": format!("echo '{TEXT}'; cmd /c exit 0; $x = 'é'; $x")});
    let cold = Shell::new(Workspace::new(&std::env::temp_dir()));
    let out = cold.execute(&command, "").await;
    assert!(
        out.content.contains(TEXT) && out.content.contains("\u{e9}"),
        "{}",
        out.content
    );
    let warm = Shell::new(Workspace::new(&std::env::temp_dir())).with_spare();
    warm.execute(&json!({"command": "echo first"}), "").await;
    for _ in 0..800 {
        if warm.spare_pid().is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(warm.spare_pid().is_some());
    let out = warm.execute(&command, "").await;
    assert!(out.content.contains(TEXT), "{}", out.content);
}

#[tokio::test]
async fn a_failing_command_still_reports_its_exit_code_with_the_encoding_set() {
    let shell = Shell::new(Workspace::new(&std::env::temp_dir()));
    let out = shell.execute(&json!({"command": "exit 7"}), "").await;
    assert!(out.content.starts_with("exit 7"), "{}", out.content);
    let out = shell
        .execute(&json!({"command": "Get-Item nowhere-at-all"}), "")
        .await;
    assert!(out.content.starts_with("exit 1"), "{}", out.content);
}

#[tokio::test]
async fn a_command_that_starts_with_using_param_or_cmdletbinding_still_works_cold_and_from_a_spare()
{
    let commands = [
        "using namespace System.Text\n[StringBuilder]::new().Append('u').ToString()",
        "# a comment\n\n  param()\n'p'",
        "<# block #>\n[CmdletBinding()]\nparam()\n'c'",
    ];
    let warm = Shell::new(Workspace::new(&std::env::temp_dir())).with_spare();
    let cold = Shell::new(Workspace::new(&std::env::temp_dir()));
    warm.execute(&json!({"command": "echo first"}), "").await;
    for (command, want) in commands.iter().zip(["u", "p", "c"]) {
        for _ in 0..800 {
            if warm.spare_pid().is_some() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        for shell in [&cold, &warm] {
            let out = shell.execute(&json!({"command": command}), "").await;
            assert!(
                out.content.starts_with("exit 0") && out.content.contains(want),
                "{command:?}: {}",
                out.content
            );
        }
    }
}
