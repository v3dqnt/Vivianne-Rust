//! The profile's saving rules, against a folder under the temp directory (never `~/.viv`).

use super::*;

fn temp() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-profile-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("creates");
    dir
}

#[test]
fn a_failed_save_leaves_the_profile_the_page_had() {
    let dir = temp();
    // A file where the profile folder should be: the save cannot create it.
    let blocked = dir.join("blocked");
    std::fs::write(&blocked, b"not a folder").expect("writes");
    let mut slot = Some(Profile {
        name: "Ada".into(),
        ..Profile::default()
    });
    let result = update_in(&mut slot, &blocked, |p| {
        p.name = "Bea".into();
        None
    });
    assert!(result.is_err(), "the save fails");
    assert_eq!(
        slot.map(|p| p.name),
        Some("Ada".to_owned()),
        "the page still shows the name that is on disk"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_saved_change_is_kept_and_the_picture_it_replaces_is_removed() {
    let dir = temp();
    let old = dir.join("avatar-1.png");
    std::fs::write(&old, b"x").expect("writes");
    let mut slot = Some(Profile {
        avatar: Some(old.clone()),
        ..Profile::default()
    });
    let result = update_in(&mut slot, &dir, |p| {
        p.name = "Bea".into();
        p.avatar.take()
    });
    assert!(result.is_ok());
    assert_eq!(slot.as_ref().map(|p| p.name.as_str()), Some("Bea"));
    assert!(!old.exists(), "the replaced picture is removed");
    let _ = std::fs::remove_dir_all(&dir);
}
