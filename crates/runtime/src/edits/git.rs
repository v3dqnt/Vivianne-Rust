//! Asking git, with a limit on how long it may take: a stalled one must not hold a run (R2.3).

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::Stdio;
use std::sync::mpsc::channel;
use std::time::Duration;

/// The longest git is waited for.
const LIMIT: Duration = Duration::from_secs(30);

/// What git printed and how it exited; `None` when it could not run or took too long.
pub(super) fn run(dir: &Path, args: &[&str], input: Option<Vec<u8>>) -> Option<(i32, Vec<u8>)> {
    run_within(dir, args, input, LIMIT)
}

fn run_within(
    dir: &Path,
    args: &[&str],
    input: Option<Vec<u8>>,
    limit: Duration,
) -> Option<(i32, Vec<u8>)> {
    let mut child = vivianne_tools::proc::quiet_std("git")
        .args(args)
        // Looking must not lock the index against the person's or the agent's own git.
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .current_dir(dir)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // Each on a thread of its own, or a full pipe would stall a healthy git.
    if let (Some(mut to), Some(input)) = (child.stdin.take(), input) {
        std::thread::spawn(move || to.write_all(&input));
    }
    let mut from = child.stdout.take()?;
    let (send, said) = channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = from.read_to_end(&mut out).map(|_| out);
        let _ = send.send(read);
    });
    let Ok(Ok(out)) = said.recv_timeout(limit) else {
        let _ = child.kill();
        let _ = child.wait();
        vivianne_core::debuglog::log("edits", format!("git {} took too long", args.join(" ")));
        return None;
    };
    Some((child.wait().ok()?.code()?, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_git_that_takes_too_long_is_given_up_on() {
        let dir = std::env::temp_dir();
        let slow = ["-c", "alias.zz=!sleep 5", "zz"];
        let started = std::time::Instant::now();
        assert_eq!(
            run_within(&dir, &slow, None, Duration::from_millis(300)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(4));
        let said = run(&dir, &["--version"], None).expect("answers");
        assert_eq!(said.0, 0);
    }
}
