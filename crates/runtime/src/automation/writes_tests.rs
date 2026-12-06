//! Changing the saved list: a change that cannot be written says so. Each test works in a folder under the temp
//! directory, never in `~/.viv`.

use super::*;

fn folder() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-automation-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("creates");
    dir
}

/// A list with one automation in it, at `path`.
fn one_automation(path: &std::path::Path) -> String {
    create_in(
        path,
        New {
            name: "Morning".into(),
            prompt: "Summarise what changed".into(),
            cron: "0 9 * * *".into(),
            ..New::default()
        },
    )
    .expect("creates")
    .id
}

/// Makes the next save fail: a save writes a temporary file beside the list, and a folder is not a file.
fn block_saves(path: &std::path::Path) {
    std::fs::create_dir(path.with_extension("tmp")).expect("blocks the temporary file");
}

#[test]
fn turning_one_off_when_the_list_cannot_be_saved_is_an_error() {
    let path = folder().join("automations.json");
    let id = one_automation(&path);
    block_saves(&path);
    assert!(
        set_enabled_in(&path, &id, false).is_err(),
        "the person is told it was not saved"
    );
}

#[test]
fn deleting_when_the_list_cannot_be_saved_is_an_error() {
    let path = folder().join("automations.json");
    let id = one_automation(&path);
    block_saves(&path);
    assert!(
        delete_in(&path, &id).is_err(),
        "the person is told it was not saved"
    );
}

#[test]
fn turning_one_off_is_saved_when_the_list_can_be_written() {
    let path = folder().join("automations.json");
    let id = one_automation(&path);
    let back = set_enabled_in(&path, &id, false).expect("saves");
    assert!(!back.enabled);
    assert!(!read(&path).iter().any(|a| a.id == id && a.enabled));
}
