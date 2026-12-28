//! A host that covers parts of `/proc`, as a cloud sandbox does. Ignored: it needs that set up by root.
//!
//! Covering alone is not enough everywhere (WSL's kernel still allows a new `/proc` then), so the refusal is made with
//! a preloaded library. Build it from this C with `gcc -shared -fPIC -o ~/noproc.so noproc.c`:
//!
//! ```c
//! #define _GNU_SOURCE
//! #include <errno.h>
//! #include <string.h>
//! #include <sys/syscall.h>
//! #include <unistd.h>
//! int mount(const char *s, const char *t, const char *type, unsigned long flags, const void *data) {
//!     if (type && !strcmp(type, "proc")) { errno = EPERM; return -1; }
//!     return syscall(SYS_mount, s, t, type, flags, data);
//! }
//! ```
//!
//! Then, as root: `unshare -m`, `mount --bind /dev/null /proc/kcore`, and run this test's binary with `--ignored` as
//! a normal user with `LD_PRELOAD` naming the library.
#![cfg(target_os = "linux")]

use std::process::Command;

use vivianne_sandbox::confine::{self, Confined};
use vivianne_sandbox::policy::{Mode, Policy};

/// Whether the script succeeded when confined; `None` when it could not be run at all.
fn sh(script: &str, policy: &Policy) -> Option<bool> {
    let argv = ["sh".to_owned(), "-c".to_owned(), script.to_owned()];
    let Confined { argv, .. } = confine::confine(&argv, policy).ok()?;
    let ran = Command::new(&argv[0]).args(&argv[1..]).status().ok()?;
    Some(ran.success())
}

#[test]
#[ignore = "needs a mount namespace with /proc covered"]
fn a_covered_proc_is_refused_until_allowed_and_then_shows_nothing_of_others() {
    let folder = std::path::PathBuf::from(format!("/var/tmp/viv-covered-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let policy = Policy::new(Mode::WorkspaceWrite, &folder, &[]).expect("policy");
    assert_eq!(
        confine::usable_backend(),
        None,
        "fail closed everywhere else"
    );

    confine::allow_without_new_proc();
    // As a rented machine does before any command.
    let _ = vivianne_sandbox::seal::seal();
    let inside = folder.join("in");
    assert_eq!(
        sh(&format!("echo a > {}", inside.display()), &policy),
        Some(true)
    );
    assert!(inside.exists());
    let outside = format!("{}-outside", folder.display());
    assert_eq!(sh(&format!("echo a > {outside}"), &policy), Some(false));

    let mut other = Command::new("sleep").arg("30").spawn().expect("sleep");
    let id = other.id();
    assert!(
        std::fs::read(format!("/proc/{id}/environ")).is_ok(),
        "the control"
    );
    assert_eq!(sh(&format!("cat /proc/{id}/environ"), &policy), Some(false));
    assert_eq!(sh(&format!("ls /proc/{id}/root/"), &policy), Some(false));
    assert_eq!(sh(&format!("kill -0 {id}"), &policy), Some(false));
    other.kill().expect("killed");
    let _ = other.wait();
    let _ = std::fs::remove_dir_all(&folder);
}
