//! `shell`: exit codes, stderr, long output, unicode output, the working folder, timeouts.
use super::harness::*;
use serde_json::json;

pub fn cases() -> Vec<Case> {
    cases![
        "shell";
        shell_echo_and_exit_zero,
        shell_nonzero_exit_reported,
        shell_stderr_captured,
        shell_long_output_bounded_and_tail_kept,
        shell_output_over_cap_says_so,
        shell_unicode_output_exact,
        shell_runs_in_workspace,
        shell_timeout_backgrounds_with_job,
        shell_no_output_is_not_blank,
        shell_spaces_and_quotes,
        shell_multiline_command,
        shell_sees_files_written_by_write,
        shell_exit_code_boundary_255,
        shell_short_timeout_honored,
    ]
}

fn sh(c: &Ctx, command: &str) -> Out {
    c.call("shell", json!({"command": command}))
}

fn repeat_cmd(n: usize, prefix: &str) -> String {
    if cfg!(windows) {
        format!("1..{n} | ForEach-Object {{ \"{prefix} $_\" }}")
    } else {
        format!("i=1; while [ $i -le {n} ]; do echo \"{prefix} $i\"; i=$((i+1)); done")
    }
}

fn shell_echo_and_exit_zero(c: &Ctx) -> Verdict {
    let r = sh(c, "echo hello-tool-task");
    r.must_work()?;
    r.must_have("hello-tool-task")?;
    ensure(
        r.has('0'.to_string().as_str()) || r.text.to_lowercase().contains("exit"),
        format!("no exit code: {}", r.brief()),
    )
}

fn shell_nonzero_exit_reported(c: &Ctx) -> Verdict {
    let r = sh(c, "exit 7");
    ensure(
        r.is_error || r.has('7'.to_string().as_str()),
        format!("exit 7 looks like success: {}", r.brief()),
    )?;
    ensure(
        r.has('7'.to_string().as_str()),
        format!("code 7 not shown: {}", r.brief()),
    )
}

fn shell_stderr_captured(c: &Ctx) -> Verdict {
    let cmd = if cfg!(windows) {
        "[Console]::Error.WriteLine('err-marker-9')"
    } else {
        "echo err-marker-9 >&2"
    };
    let r = sh(c, cmd);
    r.must_have("err-marker-9")
}

fn shell_long_output_bounded_and_tail_kept(c: &Ctx) -> Verdict {
    let r = sh(c, &repeat_cmd(50_000, "row"));
    ensure(
        r.text.len() < 200_000,
        format!("{} chars of output came back unbounded", r.text.len()),
    )?;
    ensure(
        r.has("row 50000") || r.says_cut(),
        "tail lost without a word",
    )?;
    ensure(
        r.has("row 50000"),
        "the last line (where the verdict is) is not in the result",
    )
}

fn shell_output_over_cap_says_so(c: &Ctx) -> Verdict {
    let r = sh(c, &repeat_cmd(20_000, "padding-padding-padding"));
    r.whole_or_says(
        r.has("padding-padding-padding 20000") && r.has("padding-padding-padding 1\n"),
        "20000 rows",
    )
}

fn shell_unicode_output_exact(c: &Ctx) -> Verdict {
    let r = sh(c, "echo 'caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{2713}'");
    r.must_have("caf\u{e9} \u{65e5}\u{672c}\u{8a9e} \u{2713}")
}

fn shell_runs_in_workspace(c: &Ctx) -> Verdict {
    c.put("marker-file.txt", "x")?;
    let cmd = if cfg!(windows) {
        "Get-ChildItem -Name"
    } else {
        "ls"
    };
    sh(c, cmd).must_have("marker-file.txt")
}

fn shell_timeout_backgrounds_with_job(c: &Ctx) -> Verdict {
    let cmd = if cfg!(windows) {
        "Start-Sleep -Seconds 6; echo done"
    } else {
        "sleep 6; echo done"
    };
    let r = c.call("shell", json!({"command": cmd, "timeout_secs": 1}));
    let low = r.text.to_lowercase();
    ensure(
        low.contains("background") || low.contains("job"),
        format!("a timeout without a job to collect: {}", r.brief()),
    )
}

fn shell_no_output_is_not_blank(c: &Ctx) -> Verdict {
    let cmd = if cfg!(windows) { "$null = 1" } else { "true" };
    let r = sh(c, cmd);
    ensure(
        !r.text.trim().is_empty(),
        "a silent command gives a blank result",
    )
}

fn shell_spaces_and_quotes(c: &Ctx) -> Verdict {
    let r = sh(c, "echo \"a  b\"");
    r.must_have("a  b")
}

fn shell_multiline_command(c: &Ctx) -> Verdict {
    let r = sh(c, "echo first-line\necho second-line");
    r.must_have("first-line")?;
    r.must_have("second-line")
}

fn shell_sees_files_written_by_write(c: &Ctx) -> Verdict {
    c.call(
        "write",
        json!({"path": "made.txt", "content": "via-write\n"}),
    )
    .must_work()?;
    let cmd = if cfg!(windows) {
        "Get-Content made.txt"
    } else {
        "cat made.txt"
    };
    sh(c, cmd).must_have("via-write")
}

fn shell_exit_code_boundary_255(c: &Ctx) -> Verdict {
    let r = sh(c, "exit 255");
    ensure(
        r.is_error || r.has("255"),
        format!("exit 255 looks like success: {}", r.brief()),
    )
}

fn shell_short_timeout_honored(c: &Ctx) -> Verdict {
    let cmd = if cfg!(windows) {
        "Start-Sleep -Seconds 4; echo done"
    } else {
        "sleep 4; echo done"
    };
    let r = c.call("shell", json!({"command": cmd, "timeout_secs": 1}));
    ensure(
        !r.has("done"),
        format!("timeout_secs 1 let a 4 s command finish: {}", r.brief()),
    )
}
