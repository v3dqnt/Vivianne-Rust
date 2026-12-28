//! Turning a command into a confined one. Linux uses `bwrap`, macOS `sandbox-exec` (Seatbelt), Windows a restricted
//! token through this program's own runner (`runner.rs`). Where none is usable the mode is refused rather than run
//! unconfined: a command never runs with more than the mode says.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::policy::{Mode, PROTECTED, Policy, PolicyError};

/// How completely a backend enforces the mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enforcement {
    Full,
    Partial,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Bwrap,
    Seatbelt,
    /// Writes and deletes only; reads and the network stay open.
    WindowsAcl,
    /// A throwaway container from the image `VIV_SANDBOX_IMAGE` names (`container.rs`).
    Container,
}

/// A command rewritten to run confined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Confined {
    pub argv: Vec<String>,
    pub enforcement: Enforcement,
    /// Lines in standard error that mean the policy denied a file access.
    pub denial_signatures: &'static [&'static str],
    /// Lines that mean the runner itself failed, not the command.
    pub failure_signatures: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConfineError {
    #[error(
        "sandbox mode \"{0}\" is requested but no sandbox backend is usable on this host; refusing to run the command unconfined. Install bubblewrap (Linux) or check sandbox-exec (macOS); on Windows this program cannot act as the runner. Or start Kiri, Docker or Podman and set VIV_SANDBOX_IMAGE to an image that holds your tools. Otherwise choose danger-full-access."
    )]
    Unavailable(&'static str),
    #[error("{0}")]
    Policy(#[from] PolicyError),
    #[error("danger-full-access is not confined; run the command as it is")]
    NotConfinedMode,
}

fn text(path: &std::path::Path) -> String {
    path.to_string_lossy().into_owned()
}

/// Whether this process may do without a new `/proc` ([`allow_without_new_proc`]).
static MAY_KEEP_PROC: AtomicBool = AtomicBool::new(false);
/// Set once the probe has found that only the new `/proc` is refused here.
static PROC_KEPT: AtomicBool = AtomicBool::new(false);

/// For a rented cloud machine only (`viv work --cloud`): its host covers parts of `/proc`, so the kernel lets no
/// unprivileged process mount a new one. Commands then see the host's `/proc`. Their own user namespace keeps other
/// processes' environment, files and signals shut, but command lines stay readable: nothing secret may be in one.
/// Everywhere else a refused `/proc` still refuses the command.
pub fn allow_without_new_proc() {
    MAY_KEEP_PROC.store(true, Ordering::Relaxed);
}

/// Whether `bwrap` said that what it could not do is mount the new `/proc`.
fn proc_refused(said: &str) -> bool {
    said.lines()
        .any(|line| line.starts_with("bwrap: ") && line.contains("Can't mount proc "))
}

/// `bwrap` arguments: the whole system read-only, the writable folders bound over it (their protected folders read-only
/// again), a private `/tmp`, no shared IPC, a new session (so it cannot type into the terminal), `/run` empty (no
/// D-Bus, Docker or agent sockets), and in read-only mode no network.
pub fn bwrap_args(policy: &Policy) -> Result<Vec<String>, PolicyError> {
    args_for(policy, !PROC_KEPT.load(Ordering::Relaxed))
}

fn args_for(policy: &Policy, new_proc: bool) -> Result<Vec<String>, PolicyError> {
    let mut args: Vec<String> = [
        "--ro-bind",
        "/",
        "/",
        "--dev",
        "/dev",
        "--unshare-pid",
        "--unshare-ipc",
        "--new-session",
        "--proc",
        "/proc",
        "--tmpfs",
        "/run",
        "--unsetenv",
        "DBUS_SESSION_BUS_ADDRESS",
        "--unsetenv",
        "SSH_AUTH_SOCK",
        "--die-with-parent",
    ]
    .map(str::to_owned)
    .to_vec();
    if !new_proc {
        if let Some(at) = args.iter().position(|a| a == "--proc") {
            args.drain(at..at + 2);
        }
        // `bwrap` would make one anyway when it needs to; the shut `/proc` rests on it, so it is asked for.
        args.push("--unshare-user".to_owned());
    }
    if policy.mode == Mode::ReadOnly {
        args.push("--unshare-net".to_owned());
    }
    if policy.mode == Mode::WorkspaceWrite {
        args.extend(["--tmpfs".to_owned(), "/tmp".to_owned()]);
        for root in policy.workspace_roots()? {
            args.extend(["--bind".to_owned(), text(&root), text(&root)]);
            for name in PROTECTED {
                let inside = root.join(name);
                if inside.symlink_metadata().is_ok() {
                    args.extend(["--ro-bind".to_owned(), text(&inside), text(&inside)]);
                }
            }
        }
    }
    Ok(args)
}

/// A path as a Seatbelt string.
fn quoted(path: &str) -> String {
    format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Programs that hand work to something outside the sandbox (another app, a login item, a script host).
const SEATBELT_ESCAPES: [&str; 5] = [
    "/usr/bin/open",
    "/usr/bin/osascript",
    "/bin/launchctl",
    "/usr/bin/osacompile",
    "/usr/bin/automator",
];

/// `sandbox-exec` arguments: everything allowed but writing, then writing allowed under the writable folders and denied
/// again in their protected folders; no starting the programs that reach outside, no Apple events or launchd, and in
/// read-only mode no network.
pub fn seatbelt_args(policy: &Policy) -> Result<Vec<String>, PolicyError> {
    let mut forms = vec![
        "(version 1)".to_owned(),
        "(allow default)".to_owned(),
        "(deny file-write*)".to_owned(),
        format!("(allow file-write* (literal {}))", quoted("/dev/null")),
    ];
    let roots: Vec<PathBuf> = policy.writable_roots()?;
    if !roots.is_empty() {
        let list: Vec<String> = roots
            .iter()
            .map(|r| format!("(subpath {})", quoted(&text(r))))
            .collect();
        forms.push(format!("(allow file-write* {})", list.join(" ")));
        let protected: Vec<String> = roots
            .iter()
            .flat_map(|r| {
                PROTECTED
                    .iter()
                    .map(move |name| format!("(subpath {})", quoted(&text(&r.join(name)))))
            })
            .collect();
        forms.push(format!("(deny file-write* {})", protected.join(" ")));
    }
    let escapes: Vec<String> = SEATBELT_ESCAPES
        .iter()
        .map(|p| format!("(literal {})", quoted(p)))
        .collect();
    forms.push(format!("(deny process-exec {})", escapes.join(" ")));
    forms.push("(deny appleevent-send)".to_owned());
    forms.push(
        "(deny mach-lookup (global-name \"com.apple.coreservices.launchservicesd\"))".to_owned(),
    );
    if policy.mode == Mode::ReadOnly {
        forms.push("(deny network-outbound (remote ip))".to_owned());
    }
    Ok(vec!["-p".to_owned(), forms.join(" ")])
}

/// `argv` as it must be run under `backend` to hold `policy`.
pub fn confine_with(
    backend: Backend,
    argv: &[String],
    policy: &Policy,
) -> Result<Confined, ConfineError> {
    if policy.mode == Mode::DangerFullAccess {
        return Err(ConfineError::NotConfinedMode);
    }
    if backend == Backend::Container {
        let image =
            crate::container::image().ok_or(ConfineError::Unavailable(policy.mode.as_str()))?;
        return Ok(Confined {
            argv: crate::container::confine(argv, policy, &image)?,
            enforcement: Enforcement::Full,
            denial_signatures: crate::container::DENIAL_SIGNATURES,
            failure_signatures: crate::container::FAILURE_SIGNATURES,
        });
    }
    if backend == Backend::WindowsAcl {
        let helper =
            crate::runner::helper().ok_or(ConfineError::Unavailable(policy.mode.as_str()))?;
        return windows_acl(helper, argv, policy);
    }
    let (program, profile, denial_signatures, failure_signatures): (
        _,
        _,
        &'static [&'static str],
        &'static [&'static str],
    ) = match backend {
        Backend::Bwrap => (
            "bwrap",
            bwrap_args(policy)?,
            &["read-only file system"],
            &["bwrap: "],
        ),
        Backend::WindowsAcl | Backend::Container => {
            return Err(ConfineError::Unavailable(policy.mode.as_str()));
        }
        Backend::Seatbelt => (
            "sandbox-exec",
            seatbelt_args(policy)?,
            &["operation not permitted"],
            &["sandbox-exec: "],
        ),
    };
    let mut out = vec![program.to_owned()];
    out.extend(profile);
    out.push("--".to_owned());
    out.extend(argv.iter().cloned());
    Ok(Confined {
        argv: out,
        enforcement: Enforcement::Full,
        denial_signatures,
        failure_signatures,
    })
}

/// `argv` run through the program at `helper` acting as the Windows runner.
fn windows_acl(
    helper: &std::path::Path,
    argv: &[String],
    policy: &Policy,
) -> Result<Confined, ConfineError> {
    let mut out = vec![
        text(helper),
        crate::runner::ARGUMENT.to_owned(),
        "--mode".to_owned(),
        policy.mode.as_str().to_owned(),
    ];
    for root in policy.workspace_roots()? {
        out.extend(["--writable".to_owned(), text(&root)]);
    }
    out.push("--".to_owned());
    out.extend(argv.iter().cloned());
    Ok(Confined {
        argv: out,
        enforcement: Enforcement::Partial,
        denial_signatures: &["access is denied", "is denied.", "permission denied"],
        failure_signatures: &["viv-sandbox-run: "],
    })
}

/// The backend this machine can use: the platform's runner, once it has actually run a trivial command confined.
#[must_use]
pub fn usable_backend() -> Option<Backend> {
    // A person who named an image asked for containers; it wins over the native backend when an engine answers.
    if crate::container::usable().is_some() {
        return Some(Backend::Container);
    }
    if cfg!(windows) {
        // Nothing to probe: a runner that cannot confine says so and runs nothing.
        return crate::runner::helper().map(|_| Backend::WindowsAcl);
    }
    if cfg!(target_os = "linux") {
        return usable_bwrap().then_some(Backend::Bwrap);
    }
    if !cfg!(target_os = "macos") {
        return None;
    }
    let probe = confine_with(Backend::Seatbelt, &["true".to_owned()], &probe_policy()?).ok()?;
    probed("sandbox-exec", &probe.argv[1..])
        .is_ok()
        .then_some(Backend::Seatbelt)
}

fn probe_policy() -> Option<Policy> {
    Policy::new(Mode::ReadOnly, std::path::Path::new("/"), &[]).ok()
}

/// Runs `program`; `Err` holds what it said when it failed.
fn probed(program: &str, args: &[String]) -> Result<(), String> {
    let ran = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if ran.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&ran.stderr).into_owned())
    }
}

fn usable_bwrap() -> bool {
    let Some(policy) = probe_policy() else {
        return false;
    };
    let run = |new_proc: bool| {
        let mut args = args_for(&policy, new_proc).map_err(|e| e.to_string())?;
        args.extend(["--".to_owned(), "true".to_owned()]);
        probed("bwrap", &args)
    };
    let (kept, usable) = match run(true) {
        Ok(()) => (false, true),
        Err(said) if MAY_KEEP_PROC.load(Ordering::Relaxed) && proc_refused(&said) => {
            let works = run(false).is_ok();
            (works, works)
        }
        Err(_) => (false, false),
    };
    PROC_KEPT.store(kept, Ordering::Relaxed);
    usable
}

/// Confines `argv` with this machine's backend, or says that it cannot.
pub fn confine(argv: &[String], policy: &Policy) -> Result<Confined, ConfineError> {
    if policy.mode == Mode::DangerFullAccess {
        return Err(ConfineError::NotConfinedMode);
    }
    let backend = usable_backend().ok_or(ConfineError::Unavailable(policy.mode.as_str()))?;
    confine_with(backend, argv, policy)
}

/// The line of standard error showing the runner itself failed, if the command failed that way.
#[must_use]
pub fn runner_failure<'a>(
    exit_code: Option<i32>,
    stderr: &'a str,
    signatures: &[&str],
) -> Option<&'a str> {
    if exit_code.is_none_or(|c| c == 0) {
        return None;
    }
    let wanted: Vec<String> = signatures
        .iter()
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.to_lowercase())
        .collect();
    stderr.lines().find(|line| {
        let low = line.to_lowercase();
        wanted.iter().any(|s| low.contains(s))
    })
}

/// Whether a failed command's error output shows the policy denied it.
#[must_use]
pub fn denied(exit_code: Option<i32>, stderr: &str, signatures: &[&str]) -> bool {
    runner_failure(exit_code, stderr, signatures).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(mode: Mode) -> Policy {
        let ws = std::fs::canonicalize(std::env::temp_dir()).expect("temp");
        Policy::new(mode, &ws, &[]).expect("policy")
    }

    fn argv() -> Vec<String> {
        vec!["sh".into(), "-c".into(), "echo".into()]
    }

    #[test]
    fn bwrap_is_read_only_and_binds_only_what_the_mode_opens() {
        let read =
            confine_with(Backend::Bwrap, &argv(), &policy(Mode::ReadOnly)).expect("confined");
        assert_eq!(read.argv[0], "bwrap");
        assert!(
            !read.argv.iter().any(|a| a == "--bind" || a == "/tmp"),
            "read-only opens nothing to write"
        );
        assert!(
            read.argv
                .ends_with(&["--".into(), "sh".into(), "-c".into(), "echo".into()])
        );
        assert!(
            read.argv.iter().any(|a| a == "--unshare-net"),
            "read-only has no network"
        );
        assert!(read.argv.iter().any(|a| a == "--new-session"));
        let write =
            confine_with(Backend::Bwrap, &argv(), &policy(Mode::WorkspaceWrite)).expect("confined");
        assert!(write.argv.iter().any(|a| a == "--bind"));
    }

    #[test]
    fn a_workspaces_git_folder_stays_read_only_inside_it() {
        let ws = std::env::temp_dir().join(format!("viv-protect-{}", std::process::id()));
        std::fs::create_dir_all(ws.join(".git")).expect("a folder");
        let ws = std::fs::canonicalize(&ws).expect("canonical");
        let policy = Policy::new(Mode::WorkspaceWrite, &ws, &[]).expect("policy");
        let args = bwrap_args(&policy).expect("args");
        let git = text(&ws.join(".git"));
        assert!(
            args.windows(3).any(|w| w[0] == "--ro-bind" && w[1] == git),
            "{args:?}"
        );
        let belt = seatbelt_args(&policy).expect("args");
        assert!(
            belt[1].contains("(deny file-write* (subpath ") && belt[1].contains(".git"),
            "{}",
            belt[1]
        );
        assert!(belt[1].contains("(deny process-exec"));
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn without_a_new_proc_only_that_changes_and_the_user_namespace_is_asked_for() {
        let policy = policy(Mode::WorkspaceWrite);
        let with = args_for(&policy, true).expect("args");
        let mut without = args_for(&policy, false).expect("args");
        assert!(with.windows(2).any(|w| w[0] == "--proc" && w[1] == "/proc"));
        assert!(!without.iter().any(|a| a == "--proc"));
        assert!(without.iter().any(|a| a == "--unshare-pid"));
        let at = without
            .iter()
            .position(|a| a == "--unshare-user")
            .expect("asked for");
        without.remove(at);
        let mut rest = with.clone();
        let at = rest.iter().position(|a| a == "--proc").expect("there");
        rest.drain(at..at + 2);
        assert_eq!(without, rest);
    }

    #[test]
    fn only_a_refused_proc_counts_as_one() {
        assert!(proc_refused(
            "bwrap: Can't mount proc on /newroot/proc: Operation not permitted\n"
        ));
        assert!(!proc_refused(
            "bwrap: Creating new namespace failed: Operation not permitted"
        ));
        assert!(!proc_refused("Can't mount proc on /newroot/proc"));
        assert!(!proc_refused(""));
    }

    #[test]
    fn a_seatbelt_path_cannot_end_its_own_string() {
        assert_eq!(quoted(r#"a"b\c"#), r#""a\"b\\c""#);
        let read = seatbelt_args(&policy(Mode::ReadOnly)).expect("args");
        assert!(read[1].contains("(deny file-write*)") && !read[1].contains("subpath"));
        let write = seatbelt_args(&policy(Mode::WorkspaceWrite)).expect("args");
        assert!(write[1].contains("(allow file-write* (subpath "));
    }

    #[test]
    fn full_access_is_not_wrapped_and_a_confined_mode_without_a_backend_is_refused() {
        let full = confine_with(Backend::Bwrap, &argv(), &policy(Mode::DangerFullAccess));
        assert_eq!(full, Err(ConfineError::NotConfinedMode));
        if cfg!(windows) {
            let refused = confine(&argv(), &policy(Mode::ReadOnly)).expect_err("refused");
            assert_eq!(refused, ConfineError::Unavailable("read-only"));
            assert!(
                refused
                    .to_string()
                    .contains("refusing to run the command unconfined")
            );
        }
    }

    #[test]
    fn only_a_failed_command_with_the_runners_words_is_a_runner_failure() {
        let sig = ["bwrap: "];
        assert_eq!(
            runner_failure(Some(1), "x\nBWRAP: no perms\n", &sig),
            Some("BWRAP: no perms")
        );
        assert_eq!(runner_failure(Some(0), "bwrap: x", &sig), None);
        assert_eq!(runner_failure(None, "bwrap: x", &sig), None);
        assert_eq!(runner_failure(Some(1), "anything", &[" "]), None);
        assert!(denied(
            Some(1),
            "cp: Read-only file system",
            &["read-only file system"]
        ));
    }
}
