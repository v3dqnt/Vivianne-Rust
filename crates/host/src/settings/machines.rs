//! Settings, Machines: the saved machines and what can be changed about them. Sign-in, host keys and jump hosts stay with
//! OpenSSH.

use std::path::Path;

use serde::Serialize;
use vivianne_remote::catalog::{self, Catalog};
use vivianne_remote::client::{Hub, View};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Saved {
    pub id: String,
    pub label: String,
    pub target: String,
    pub session: String,
    pub enabled: bool,
    /// `! auth`, `! error`, or nothing.
    pub badge: String,
    pub status: String,
    /// How many threads and runs it has; empty when nothing is known.
    pub summary: String,
    /// What is shown is what it last said.
    pub cached: bool,
}

/// What is wrong with a machine's address as typed: an ssh alias, `user@host` or an `ssh://` address has no spaces.
#[must_use]
pub fn target_problem(text: &str) -> Option<&'static str> {
    text.trim()
        .contains(char::is_whitespace)
        .then_some("An address has no spaces: an ssh alias, user@host, or ssh://user@host:2222.")
}

fn summary(view: &View) -> String {
    if view.is_cached() && view.threads.is_empty() {
        return String::new();
    }
    let threads = view.threads.len();
    let mut said = format!("{threads} thread{}", if threads == 1 { "" } else { "s" });
    if !view.runs.is_empty() {
        said.push_str(&format!(", {} running", view.runs.len()));
    }
    if view.is_cached() {
        said.push_str(" (last seen)");
    }
    said
}

#[must_use]
pub fn saved(view: &View) -> Saved {
    Saved {
        id: view.machine.id.clone(),
        label: view.machine.label.clone(),
        target: view.machine.target.clone(),
        session: view.machine.session.clone(),
        enabled: view.machine.enabled,
        badge: view.badge().to_owned(),
        status: view.status_text(),
        summary: summary(view),
        cached: view.is_cached(),
    }
}

/// The saved machines as their links see them.
#[must_use]
pub fn list() -> Vec<Saved> {
    Hub::global().views().iter().map(saved).collect()
}

fn edit(
    file: &Path,
    change: impl FnOnce(&mut Catalog) -> Result<(), String>,
) -> Result<(), String> {
    let mut catalog = Catalog::load_from(file)?;
    change(&mut catalog)?;
    catalog.save_to(file)
}

/// # Errors
/// An address or label that is refused, or a machines file that cannot be read or written.
pub fn add_in(file: &Path, target: &str, label: &str) -> Result<(), String> {
    let label = (!label.trim().is_empty()).then(|| label.trim());
    edit(file, |catalog| {
        catalog.add(target.trim(), label, None).map(drop)
    })
}

/// # Errors
/// No machine with that id, or a machines file that cannot be read or written.
pub fn set_enabled_in(file: &Path, id: &str, on: bool) -> Result<(), String> {
    edit(file, |catalog| catalog.set_enabled(id, on).map(drop))
}

/// Only this app's link goes; what runs on the machine keeps running.
///
/// # Errors
/// No machine with that id, or a machines file that cannot be read or written.
pub fn remove_in(file: &Path, id: &str) -> Result<(), String> {
    edit(file, |catalog| catalog.remove(id).map(drop))
}

fn linked(done: Result<(), String>) -> Result<(), String> {
    if done.is_ok() {
        crate::services::sync_machines();
    }
    done
}

/// # Errors
/// As `add_in`.
pub fn add(target: &str, label: &str) -> Result<(), String> {
    linked(add_in(&catalog::path(), target, label))
}

/// # Errors
/// As `set_enabled_in`.
pub fn set_enabled(id: &str, on: bool) -> Result<(), String> {
    linked(set_enabled_in(&catalog::path(), id, on))
}

/// # Errors
/// As `remove_in`.
pub fn remove(id: &str) -> Result<(), String> {
    linked(remove_in(&catalog::path(), id))
}

pub fn reconnect(id: &str) {
    Hub::global().retry_now(id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_with_a_space_is_a_problem_in_words() {
        assert!(target_problem("me@host").is_none());
        assert!(target_problem("ssh://me@host:2222").is_none());
        assert!(target_problem("  workbox ").is_none());
        assert!(target_problem("my box").is_some_and(|why| why.contains("no spaces")));
    }

    #[test]
    fn a_machine_is_added_turned_off_and_removed_in_its_file() {
        let dir = std::env::temp_dir().join(format!("viv-host-machines-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a temporary folder");
        let file = dir.join("machines.json");
        add_in(&file, " me@example.test ", " box ").expect("added");
        let catalog = Catalog::load_from(&file).expect("read");
        let id = catalog.find("box").expect("the machine").id.clone();
        set_enabled_in(&file, &id, false).expect("turned off");
        assert!(
            !Catalog::load_from(&file)
                .expect("read")
                .find(&id)
                .expect("still there")
                .enabled
        );
        remove_in(&file, &id).expect("removed");
        assert!(Catalog::load_from(&file).expect("read").find(&id).is_none());
        assert!(remove_in(&file, &id).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
