//! A rented machine's keys and token reach no file.

use std::path::Path;

const CHILD: &str = "VIV_RENTED_KEYS_CHILD";

fn holds(folder: &Path, text: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return false;
    };
    entries.filter_map(Result::ok).any(|entry| {
        let path = entry.path();
        if path.is_dir() {
            holds(&path, text)
        } else {
            std::fs::read(&path).is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(text))
        }
    })
}

/// Runs in a process of its own: the switch is for the whole process, and the home is set by variable.
#[test]
fn a_rented_machines_keys_stay_in_memory() {
    let Some(home) = std::env::var_os(CHILD).map(std::path::PathBuf::from) else {
        let home = std::env::temp_dir().join(format!("viv-rented-{}", std::process::id()));
        let status = std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .args(["--exact", "a_rented_machines_keys_stay_in_memory"])
                .env(CHILD, &home)
                .env("VIV_HOME", &home)
                .env("VIV_OFFLINE_SIGNINS", "1")
                .status()
        });
        let _ = std::fs::remove_dir_all(&home);
        assert!(status.is_ok_and(|s| s.success()));
        return;
    };
    // A file a job could have left: it is not believed.
    let file = home.join("agent").join("auth.json");
    let planted = r#"{"openai":{"type":"api_key","key":"planted"}}"#;
    assert!(std::fs::create_dir_all(home.join("agent")).is_ok());
    assert!(std::fs::write(&file, planted).is_ok());
    let given = r#"{"worker":"w1","token":"canary-token","address":"http://127.0.0.1:9",
        "keys":{"anthropic":"canary-key"}}"#;
    let runtime = tokio::runtime::Runtime::new();
    let settled = runtime.map(|r| r.block_on(vivianne_host::work::settle(given)).is_ok());
    assert!(settled.is_ok_and(|ok| ok));

    let stored = vivianne_ai::host::stored_api_key;
    assert_eq!(stored("anthropic").as_deref(), Some("canary-key"));
    assert_eq!(stored("openai"), None);
    assert!(
        holds(&home, "planted"),
        "the control: files are looked through"
    );
    assert!(!holds(&home, "canary-"));
}
