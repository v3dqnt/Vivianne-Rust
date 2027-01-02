//! Every store that reads a file and writes it back: a damaged file is kept aside, an unreadable one stops the save.

use std::path::{Path, PathBuf};

use crate::review::author::PullRef;

fn folder() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-damaged-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).expect("a folder");
    dir
}

/// Holds `path` so it cannot be read, while a rename over it would still succeed.
fn unreadable(path: &Path) -> impl Drop {
    // The fields are only read where unlocking needs them.
    #[allow(dead_code)]
    struct Held(std::fs::File, PathBuf);
    impl Drop for Held {
        fn drop(&mut self) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                let _ = std::fs::set_permissions(&self.1, std::fs::Permissions::from_mode(0o600));
            }
        }
    }
    let mut open = std::fs::OpenOptions::new();
    open.read(true);
    // Share delete only: a second reader is refused.
    #[cfg(windows)]
    std::os::windows::fs::OpenOptionsExt::share_mode(&mut open, 4);
    let file = open.open(path).expect("held");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0)).expect("locked");
    }
    Held(file, path.to_owned())
}

/// Saves over `path` twice while it is damaged, then once while it cannot be read.
fn keeps(path: &Path, save: impl Fn() -> Result<(), String>) {
    let aside = |n: &str| PathBuf::from(format!("{}.damaged{n}", path.display()));
    std::fs::write(path, "first, not json").expect("written");
    save().expect("saves over a damaged file");
    std::fs::write(path, b"second \xff not text").expect("written");
    save().expect("saves again");
    assert_eq!(
        std::fs::read(aside("")).expect("the first copy"),
        b"first, not json"
    );
    assert_eq!(
        std::fs::read(aside("-2")).expect("the second copy"),
        b"second \xff not text"
    );

    let before = std::fs::read(path).expect("read");
    let held = unreadable(path);
    let said = save();
    drop(held);
    assert!(said.is_err(), "an unreadable file must fail the save");
    assert_eq!(std::fs::read(path).expect("read"), before);
    assert!(!aside("-3").exists());
}

#[test]
fn projects_are_kept() {
    let dir = folder();
    let file = dir.join("projects.json");
    keeps(&file, || {
        // A folder not in the list yet, so each call saves.
        let new = dir.join(uuid::Uuid::new_v4().to_string());
        crate::projects::add_folder_in(&file, &new).map(drop)
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn review_links_are_kept() {
    let dir = folder();
    let pull = PullRef {
        repo: "me/app".into(),
        number: 1,
    };
    keeps(&dir.join("links.json"), || {
        crate::review::store::put(&dir, "links.json", &pull, "t".to_owned())
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn source_control_settings_are_kept() {
    let dir = folder();
    let file = dir.join("source-control.json");
    keeps(&file, || {
        crate::source_control::settings::update_in(&file, None, |l| l.github = Some(false))
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_list_of_imported_threads_is_kept() {
    let dir = folder();
    keeps(&dir.join("imports.map"), || {
        crate::store::mark_imported_in(&dir, "t1", "Agent")
    });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn automations_are_kept() {
    let dir = folder();
    let file = dir.join("automations.json");
    keeps(&file, || {
        let new = crate::automation::New {
            name: "n".to_owned(),
            prompt: "p".to_owned(),
            folder: Some(dir.display().to_string()),
            ..crate::automation::New::default()
        };
        crate::automation::create_in(&file, new).map(drop)
    });
    let _ = std::fs::remove_dir_all(dir);
}
