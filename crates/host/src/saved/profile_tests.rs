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

const PNG: &[u8] = b"\x89PNG\r\n\x1a\nxxxx";

#[test]
fn a_sign_in_fills_a_blank_name_and_photo() {
    let dir = temp();
    let mut slot = None;
    adopt_in(&mut slot, &dir, Some("  Ann Lee "), Some((PNG, "png"))).expect("adopted");
    let shown = read_in(&dir);
    assert_eq!(shown.name, "Ann Lee");
    let photo = shown.avatar.expect("a photo");
    assert_eq!(std::fs::read(photo).expect("reads"), PNG);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_the_person_chose_is_never_replaced() {
    let dir = temp();
    let chosen = dir.join("avatar-1.png");
    std::fs::write(&chosen, b"mine").expect("writes");
    write_in(
        &dir,
        &Profile {
            name: "My Own Name".into(),
            bio: String::new(),
            avatar: Some(chosen.clone()),
            banner: None,
        },
    )
    .expect("saves");
    let mut slot = None;
    adopt_in(&mut slot, &dir, Some("Ann Lee"), Some((PNG, "png"))).expect("nothing to do");
    let shown = read_in(&dir);
    assert_eq!(shown.name, "My Own Name");
    assert_eq!(shown.avatar, Some(chosen));
    // Their own photo is the only file there: nothing was fetched into the folder.
    let photos = std::fs::read_dir(&dir)
        .expect("lists")
        .filter(|e| {
            e.as_ref()
                .is_ok_and(|e| e.file_name().to_string_lossy().starts_with("avatar-"))
        })
        .count();
    assert_eq!(photos, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_name_made_up_from_the_computers_account_still_counts_as_not_chosen() {
    let dir = temp();
    write_in(
        &dir,
        &Profile {
            name: default_name(),
            ..Profile::default()
        },
    )
    .expect("saves");
    adopt_in(&mut None, &dir, Some("Ann Lee"), None).expect("adopted");
    assert_eq!(read_in(&dir).name, "Ann Lee");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn only_a_plain_name_and_a_small_known_picture_are_taken() {
    let dir = temp();
    let big = vec![0_u8; usize::try_from(MAX_IMAGE_BYTES).expect("fits") + 1];
    for (name, picture) in [
        (Some("line\nbreak"), None),
        (Some("bell\u{7}"), None),
        (Some("   "), None),
        (None, Some((&b"MZ"[..], "exe"))),
        (None, Some((&b"x"[..], "svg"))),
        (None, Some((&big[..], "png"))),
    ] {
        adopt_in(&mut None, &dir, name, picture).expect("ignored");
        assert!(!file(&dir).exists(), "{name:?} changed the profile");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_name_is_cut_to_sixty_characters() {
    let dir = temp();
    adopt_in(&mut None, &dir, Some(&"é".repeat(100)), None).expect("adopted");
    assert_eq!(read_in(&dir).name.chars().count(), 60);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_failed_save_leaves_no_picture_behind() {
    let dir = temp();
    // The profile file's place is taken by a folder, so writing it fails after the picture was written.
    std::fs::create_dir_all(file(&dir)).expect("blocks");
    assert!(adopt_in(&mut None, &dir, None, Some((PNG, "png"))).is_err());
    let left = std::fs::read_dir(&dir)
        .expect("lists")
        .filter(|e| {
            e.as_ref()
                .is_ok_and(|e| e.file_name().to_string_lossy().starts_with("avatar-"))
        })
        .count();
    assert_eq!(left, 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bio_is_plain_text_of_limited_length_and_the_account_wins_when_it_was_edited_there() {
    assert_eq!(clean_bio("  hi\r\nthere "), Ok("hi\nthere".to_owned()));
    assert!(clean_bio("bell\u{7}").is_err());
    assert!(clean_bio(&"a".repeat(MAX_BIO + 1)).is_err());
    assert!(
        clean_bio(&"é".repeat(MAX_BIO)).is_ok(),
        "counted in characters"
    );
    let dir = temp();
    let mut slot = None;
    update_in(&mut slot, &dir, |p| {
        p.name = "Mine".into();
        p.bio = "old".into();
        None
    })
    .expect("saved");
    // What the account says replaces name and bio, and never the pictures.
    update_in(&mut slot, &dir, |p| {
        p.name = "Ann".into();
        p.bio = "from the account".into();
        None
    })
    .expect("applied");
    let back = read_in(&dir);
    assert_eq!(
        (back.name.as_str(), back.bio.as_str()),
        ("Ann", "from the account")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
