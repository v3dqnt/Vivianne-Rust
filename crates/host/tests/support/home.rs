//! A process of its own with a temporary `VIV_HOME` for a test, since where the app saves is read from the
//! environment.

const CHILD: &str = "VIV_HOST_TEST_CHILD";

/// `true` in the child, which has a home of its own. In the parent it runs the child and checks it passed.
pub fn in_own_home() -> bool {
    // A test's thread is named by its path, which is what `--exact` takes.
    let current = std::thread::current();
    let test = current.name().unwrap();
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let home = std::env::temp_dir().join(format!(
        "viv-host-{}-{}",
        test.replace(':', "-"),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(CHILD, "1")
        .env("VIV_HOME", &home)
        // The offline provider answers, so a test needs no key.
        .env("VIV_DEMO", "1")
        .status()
        .unwrap();
    let _ = std::fs::remove_dir_all(&home);
    assert!(status.success(), "{test} failed in its own home");
    false
}
