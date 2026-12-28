//! A sealed process cannot be read by its own user, from outside or through a path in it.
#![cfg(target_os = "linux")]

use std::process::Command;

use vivianne_sandbox::seal::seal;

/// Whether another process of this user can open this one's `what`.
fn outsider_reads(what: &str) -> bool {
    let script = format!("head -c0 /proc/{}/{what}", std::process::id());
    Command::new("sh")
        .args(["-c", &script])
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn a_sealed_process_cannot_be_read() {
    assert!(outsider_reads("environ"), "the control");
    assert!(
        std::fs::File::open("/proc/self/environ").is_ok(),
        "the control"
    );
    let link = std::env::temp_dir().join(format!("viv-sealed-{}", std::process::id()));
    std::os::unix::fs::symlink("/proc/self/mem", &link).ok();

    // It refuses without `--no-new-privs`, having hidden itself already.
    let _ = seal();

    for what in ["environ", "mem"] {
        assert!(!outsider_reads(what), "{what}");
        assert!(
            std::fs::File::open(format!("/proc/self/{what}")).is_err(),
            "{what}"
        );
    }
    assert!(std::fs::File::open(&link).is_err(), "through a link");
    let _ = std::fs::remove_file(&link);
}
