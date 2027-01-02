use serde_json::json;

use super::verify::compacted;
use super::*;
use crate::builtin::Tool;
use crate::testing::scratch as scratch_dir;

fn editor(ws: &Workspace) -> EditFile {
    EditFile::new(ws.clone()).with_verify(Shell::new(ws.clone()), crate::economy::Switch::on())
}

fn project(name: &str) -> Workspace {
    let dir = scratch_dir(name);
    std::fs::write(dir.join("a.txt"), "one\ntwo\nthree\nfour\n").unwrap();
    Workspace::new(&dir)
}

#[tokio::test]
async fn a_passing_check_comes_back_in_the_edits_own_result() {
    let ws = project("verify-pass");
    let out = editor(&ws)
        .execute(
            &json!({"path": "a.txt", "old_string": "two", "new_string": "2", "verify": "echo fine"}),
            "",
        )
        .await;
    assert!(!out.is_error, "{}", out.content);
    assert!(
        out.content.contains("verify `echo fine`: PASS") && out.content.contains("fine"),
        "{}",
        out.content
    );
    assert_eq!(
        std::fs::read_to_string(ws.root().join("a.txt")).unwrap(),
        "one\n2\nthree\nfour\n"
    );
}

#[tokio::test]
async fn a_failing_check_shows_the_error_and_the_source_it_names() {
    let ws = project("verify-fail");
    let out = editor(&ws)
        .execute(
            &json!({"path": "a.txt", "old_string": "three", "new_string": "3",
                "verify": "echo \"error: boom --> a.txt:3:1\"; exit 1"}),
            "",
        )
        .await;
    // The edit stands; the check's failure is information, not an error of the edit.
    assert!(!out.is_error, "{}", out.content);
    assert!(
        out.content.contains("FAIL (exit 1)") && out.content.contains("error: boom"),
        "{}",
        out.content
    );
    assert!(
        out.content.contains(">    3 | 3") && out.content.contains("    2 | two"),
        "{}",
        out.content
    );
}

#[tokio::test]
async fn no_check_runs_when_the_edit_itself_fails() {
    let ws = project("verify-skip");
    let marker = ws.root().join("ran.txt");
    let out = editor(&ws)
        .execute(
            &json!({"path": "a.txt", "old_string": "absent", "new_string": "x",
                "verify": format!("echo hi > {}", marker.display())}),
            "",
        )
        .await;
    assert!(out.is_error && !marker.exists(), "{}", out.content);
}

#[tokio::test]
async fn a_miss_says_where_the_text_really_is() {
    let ws = project("near");
    std::fs::write(
        ws.root().join("b.rs"),
        "fn a() {\n    let x = 1;\n    let y = 2;\n}\n",
    )
    .unwrap();
    let out = editor(&ws)
        .execute(
            &json!({"path": "b.rs", "old_string": "let x = 1;\nlet y = 2;", "new_string": "let z = 3;"}),
            "",
        )
        .await;
    assert!(
        out.is_error
            && out.content.contains("different spacing")
            && out.content.contains("    2|     let x = 1;"),
        "{}",
        out.content
    );
    let twice = editor(&ws)
        .execute(
            &json!({"path": "a.txt", "old_string": "o", "new_string": "0"}),
            "",
        )
        .await;
    assert!(
        twice.is_error && twice.content.contains("matches 3 times (lines 1, 2, 4)"),
        "{}",
        twice.content
    );
}

#[tokio::test]
async fn with_the_experiment_off_edit_and_shell_are_the_conventional_ones() {
    let ws = project("off");
    let off = EditFile::new(ws.clone())
        .with_verify(Shell::new(ws.clone()), crate::economy::Switch::default());
    let marker = ws.root().join("ran.txt");
    let out = off
        .execute(
            &json!({"path": "a.txt", "old_string": "two", "new_string": "2",
                "verify": format!("echo hi > {}", marker.display())}),
            "",
        )
        .await;
    // The edit is made, the check is not run and not mentioned.
    assert!(
        !out.is_error && !out.content.contains("verify") && !marker.exists(),
        "{}",
        out.content
    );
    let miss = off
        .execute(
            &json!({"path": "a.txt", "old_string": "absent", "new_string": "x"}),
            "",
        )
        .await;
    assert_eq!(miss.content, "`old_string` not found");
    assert_eq!(
        SimpleTool::timeout(&off),
        Some(crate::builtin::FILE_TOOL_LIMIT)
    );
    let shell = Shell::new(ws.clone());
    let plain = shell
        .execute(&json!({"command": "echo done", "compact": true}), "")
        .await;
    assert!(plain.content.starts_with("exit 0\n"), "{}", plain.content);
}

#[tokio::test]
async fn shell_compact_turns_a_pass_into_a_line_and_a_failure_into_its_errors() {
    let ws = project("shell-compact");
    let shell = Shell::new(ws.clone()).with_economy(crate::economy::Switch::on());
    let pass = shell
        .execute(&json!({"command": "echo done", "compact": true}), "")
        .await;
    assert!(
        pass.content.starts_with("PASS") && pass.content.contains("done"),
        "{}",
        pass.content
    );
    let fail = shell
        .execute(
            &json!({"command": "echo \"error: bad --> a.txt:2:1\"; exit 2", "compact": true}),
            "",
        )
        .await;
    assert!(
        fail.content.starts_with("FAIL (exit 2)") && fail.content.contains("    2 | two"),
        "{}",
        fail.content
    );
    // Not asked for: the output is left as it was.
    let plain = shell.execute(&json!({"command": "echo done"}), "").await;
    assert!(plain.content.starts_with("exit 0\n"), "{}", plain.content);
}

#[test]
fn notes_after_a_long_result_are_kept_whole_and_the_result_is_not_called_ok_over_them() {
    let body = "line of output that goes on\n".repeat(40);
    let denied = "[sandbox: file access denied under workspace-write mode]\n[sandbox: escalation available — retry this exact command once with sandbox_permissions (the narrowest wider mode that suffices) + justification; the approval prompt asks the user]";
    let partly = "[the command ended with no output in a shell started ahead of the call. If that is not what it should do, the shell may have been stopped and the command may have partly run: check what it did before running it again]";
    for (code, note) in [(0, partly), (1, denied), (0, denied)] {
        let text = format!("exit {code}\n{body}\n{note}");
        let out = compacted(
            Path::new("."),
            SimpleOutput {
                text,
                details: None,
            },
        );
        assert!(out.text.ends_with(note), "{}", out.text);
        assert!(
            !out.text.contains(&format!("ok: {}", &note[..10])),
            "{}",
            out.text
        );
    }
    // With nothing else to say, a note is not put after "ok".
    let only = compacted(
        Path::new("."),
        SimpleOutput {
            text: format!("exit 0\n\n{partly}"),
            details: None,
        },
    );
    assert!(
        only.text.ends_with(partly) && !only.text.contains("ok"),
        "{}",
        only.text
    );
}
