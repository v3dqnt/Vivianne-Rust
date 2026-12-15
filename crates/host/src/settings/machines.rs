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

/// # Errors
/// An unknown machine or an empty name.
pub fn rename_in(file: &Path, id: &str, label: &str) -> Result<(), String> {
    let label = label.trim();
    if label.is_empty() {
        return Err("A name can't be empty.".to_owned());
    }
    let mut saved = Catalog::load_from(file)?;
    saved.rename(id, label)?;
    saved.save_to(file)
}

/// # Errors
/// As `rename_in`.
pub fn rename(id: &str, label: &str) -> Result<(), String> {
    linked(rename_in(&catalog::path(), id, label))
}

/// The hosts in the person's `~/.ssh/config`, to pick from.
#[must_use]
pub fn config_hosts() -> Vec<vivianne_remote::ssh_config::ConfigHost> {
    vivianne_remote::ssh_config::hosts()
}

/// Logs in to `target` and says where it stands. `trust_new_key` only after the person has seen the fingerprints.
pub async fn check(target: &str, trust_new_key: bool) -> vivianne_remote::check::Step {
    vivianne_remote::check::check(target.trim(), trust_new_key).await
}

/// What is asked before installing, and what would be copied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlan {
    pub question: String,
    pub already: Vec<String>,
    pub sha256: String,
    pub source: String,
}

static READY: std::sync::Mutex<Vec<(String, vivianne_remote::install::Prepared)>> =
    std::sync::Mutex::new(Vec::new());

fn machine_for(target: &str) -> catalog::SavedMachine {
    catalog::SavedMachine {
        id: String::new(),
        label: target.to_owned(),
        target: target.to_owned(),
        session: "default".to_owned(),
        enabled: true,
    }
}

/// Looks at `target` and gets viv ready to install, changing nothing there.
pub async fn install_plan(target: &str) -> Result<InstallPlan, String> {
    let target = target.trim();
    let prepared = vivianne_remote::install::prepare(&machine_for(target)).await?;
    let plan = InstallPlan {
        question: prepared.question.clone(),
        already: prepared.already.clone(),
        sha256: prepared.sha256.clone(),
        source: prepared.source.clone(),
    };
    let mut ready = READY.lock().unwrap_or_else(|e| e.into_inner());
    ready.retain(|(t, _)| t != target);
    if plan.already.is_empty() {
        ready.push((target.to_owned(), prepared));
    }
    Ok(plan)
}

/// Installs what [`install_plan`] showed, once the person has said yes to its question.
pub async fn install_run(target: &str) -> Result<String, String> {
    let target = target.trim();
    let prepared = {
        let mut ready = READY.lock().unwrap_or_else(|e| e.into_inner());
        let at = ready
            .iter()
            .position(|(t, _)| t == target)
            .ok_or("Nothing was prepared for that machine: look at it first.")?;
        ready.remove(at).1
    };
    vivianne_remote::install::install_prepared(
        &machine_for(target),
        &prepared,
        vivianne_remote::install::Confirmed::after_asking(),
    )
    .await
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

    #[tokio::test]
    async fn nothing_is_installed_that_was_not_looked_at_first() {
        let said = install_run("nobody@nowhere.invalid").await.unwrap_err();
        assert!(said.contains("look at it first"), "{said}");
    }
}
