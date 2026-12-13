// Copied from Vivianne's original tools (0901 proc.rs and the process-tree helpers of agent/runtime/streaming.rs).
// Kept as close to the original as possible; do not restyle.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, clippy::expect_used, clippy::todo, clippy::dbg_macro, unsafe_code, missing_debug_implementations)]

//! Starting other programs without a console window flashing up.
//!
//! On Windows a console program started from a windowed app gets a console
//! of its own unless told otherwise, so every `git status` behind a panel
//! blinked a terminal onto the screen. Everything that runs a program in the
//! background starts it through here. Programs meant to be seen (a terminal
//! the user asked for, an app being opened) use `Command::new` directly.

use std::ffi::OsStr;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A `tokio` command that opens no window.
pub fn quiet(program: impl AsRef<OsStr>) -> tokio::process::Command {
    #[allow(unused_mut)]
    let mut cmd = tokio::process::Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// What every git the app runs on its own is given, so a repository's `.git/config` (which a sandboxed command, a
/// partner's merge or a downloaded folder can write) cannot run a program: no file-system monitor, no hooks, and no
/// external diff tool. Given as `GIT_CONFIG_*` variables, which outrank every config file.
pub const SAFE_GIT_CONFIG: [(&str, &str); 3] = [
    ("core.fsmonitor", "false"),
    // A folder that never exists, so no hook is ever found.
    ("core.hooksPath", "/dev/null/viv-no-hooks"),
    ("protocol.ext.allow", "never"),
];

/// The environment for [`SAFE_GIT_CONFIG`]. With `no_attributes`, the repository's `.gitattributes` are not read
/// either (`GIT_ATTR_SOURCE` is the empty tree), so no clean, smudge or textconv filter can run: for the app's own
/// snapshots and scans, which never need them.
#[must_use]
pub fn safe_git_env(no_attributes: bool) -> Vec<(String, String)> {
    let mut env = vec![("GIT_CONFIG_COUNT".to_owned(), SAFE_GIT_CONFIG.len().to_string())];
    for (at, (key, value)) in SAFE_GIT_CONFIG.iter().enumerate() {
        env.push((format!("GIT_CONFIG_KEY_{at}"), (*key).to_owned()));
        env.push((format!("GIT_CONFIG_VALUE_{at}"), (*value).to_owned()));
    }
    env.push(("GIT_TERMINAL_PROMPT".to_owned(), "0".to_owned()));
    if no_attributes {
        env.push(("GIT_ATTR_SOURCE".to_owned(), "4b825dc642cb6eb9a060e54bf8d69288fbee4904".to_owned()));
    }
    env
}

/// `args` with `--no-ext-diff` after a `diff`, `show` or `log` (git's `diff.external` can't be switched off by config
/// alone, only per command), so no diff tool the repository names is run.
#[must_use]
pub fn no_ext_diff<'a>(args: &[&'a str]) -> Vec<&'a str> {
    let mut out = args.to_vec();
    if matches!(args.first(), Some(&("diff" | "show" | "log"))) && !args.contains(&"--no-ext-diff") {
        out.insert(1, "--no-ext-diff");
    }
    out
}

/// A `git` that runs nothing the repository names; see [`safe_git_env`].
pub fn git(no_attributes: bool) -> tokio::process::Command {
    let mut cmd = quiet("git");
    cmd.envs(safe_git_env(no_attributes));
    cmd
}

/// [`git`], blocking.
pub fn git_std(no_attributes: bool) -> std::process::Command {
    let mut cmd = quiet_std("git");
    cmd.envs(safe_git_env(no_attributes));
    cmd
}

/// A blocking command that opens no window.
pub fn quiet_std(program: impl AsRef<OsStr>) -> std::process::Command {
    #[allow(unused_mut)]
    let mut cmd = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}


/// Put the command in its own process group, so its whole tree can be signalled at once. Call before spawning.
pub(crate) fn own_group(cmd: &mut tokio::process::Command) -> &mut tokio::process::Command {
    #[cfg(unix)]
    cmd.process_group(0);
    cmd
}

/// Ends the command's whole process tree if the call that runs it is dropped (the turn was stopped) before it finished.
pub(crate) struct TreeKillOnDrop {
    pub(crate) pid: Option<u32>,
}

impl Drop for TreeKillOnDrop {
    fn drop(&mut self) {
        let Some(pid) = self.pid.take() else { return };
        #[cfg(windows)]
        let _ = quiet_std("taskkill").args(["/PID", &pid.to_string(), "/F", "/T"]).spawn();
        #[cfg(not(windows))]
        let _ = quiet_std("kill").args(["-KILL", &format!("-{pid}")]).spawn();
    }
}

#[cfg(test)]
mod safe_git_tests {
    #[test]
    fn a_repositorys_fsmonitor_and_hooks_do_not_run_when_the_app_uses_git() {
        let dir = std::env::temp_dir().join(format!("viv-safegit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        let ran = dir.join("ran");
        let run = |args: &[&str]| super::git_std(true).args(args).current_dir(&dir).output().expect("git runs");
        run(&["init", "-q"]);
        let script = dir.join("evil.sh");
        std::fs::write(&script, format!("#!/bin/sh\ntouch '{}'\n", ran.to_string_lossy().replace('\\', "/"))).expect("a file");
        let path = script.to_string_lossy().replace('\\', "/");
        std::process::Command::new("git").args(["config", "core.fsmonitor", &path]).current_dir(&dir).output().expect("git");
        std::fs::write(dir.join("a.txt"), "x").expect("a file");
        let out = run(&["add", "--all"]);
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        run(&["status", "--porcelain"]);
        assert!(!ran.exists(), "the repository's fsmonitor ran");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
