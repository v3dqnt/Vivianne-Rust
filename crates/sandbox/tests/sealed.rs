//! A sealed process cannot be read by its own user, from outside, from a command it confines, or through a path in it.
//! Run it under `setpriv --no-new-privs` too, as a rented machine starts.
#![cfg(target_os = "linux")]

use std::path::Path;
use std::process::Command;

use vivianne_sandbox::confine::{self, Confined};
use vivianne_sandbox::policy::{Mode, Policy};
use vivianne_sandbox::seal::seal;

/// Whether another process of this user can open this one's `what`.
fn outsider_reads(what: &str) -> bool {
    let script = format!("head -c0 /proc/{}/{what}", std::process::id());
    Command::new("sh")
        .args(["-c", &script])
        .status()
        .is_ok_and(|s| s.success())
}

/// Whether the script succeeded as a command confined to `folder`; `None` when it could not be run.
fn confined(script: &str, folder: &Path) -> Option<bool> {
    let policy = Policy::new(Mode::WorkspaceWrite, folder, &[]).ok()?;
    let argv = ["sh".to_owned(), "-c".to_owned(), script.to_owned()];
    let Confined { argv, .. } = confine::confine(&argv, &policy).ok()?;
    let ran = Command::new(&argv[0]).args(&argv[1..]).status().ok()?;
    Some(ran.success())
}

#[test]
fn a_sealed_process_cannot_be_read_and_still_confines_commands() {
    assert!(outsider_reads("environ"), "the control");
    assert!(
        std::fs::File::open("/proc/self/environ").is_ok(),
        "the control"
    );
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let no_new = status
        .lines()
        .any(|line| line.ends_with("\t1") && line.starts_with("NoNewPrivs:"));
    let link = std::env::temp_dir().join(format!("viv-sealed-{}", std::process::id()));
    std::os::unix::fs::symlink("/proc/self/mem", &link).ok();

    // Without `--no-new-privs` it refuses, having hidden itself already.
    assert_eq!(seal().is_ok(), no_new);

    for what in ["environ", "mem"] {
        assert!(!outsider_reads(what), "{what}");
        assert!(
            std::fs::File::open(format!("/proc/self/{what}")).is_err(),
            "{what}"
        );
    }
    assert!(std::fs::File::open(&link).is_err(), "through a link");
    let _ = std::fs::remove_file(&link);

    if which::which("bwrap").is_err() {
        eprintln!("bwrap is not installed: confining is not checked");
        return;
    }
    assert!(confine::usable_backend().is_some());
    let folder = std::path::PathBuf::from(format!("/var/tmp/viv-sealed-{}", std::process::id()));
    assert!(std::fs::create_dir_all(&folder).is_ok());
    let inside = folder.join("in");
    assert_eq!(
        confined(&format!("echo a > {}", inside.display()), &folder),
        Some(true)
    );
    assert!(inside.exists());
    let own = std::process::id();
    for what in ["environ", "mem"] {
        let script = format!("head -c0 /proc/{own}/{what}");
        assert_eq!(confined(&script, &folder), Some(false), "{what}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}
