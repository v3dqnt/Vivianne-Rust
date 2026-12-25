//! Which project a folder is, wherever it lies: the same repository on two computers is one project. What is known of
//! a project is also kept in the memory of all of them (`CODE_ROOT`), so an agent in one can look back at another.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};

use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::facts::{About, Brought, Known, New, Source, slots};
use crate::state::{self, CODE_ROOT, state_snapshot};
use crate::stores::{self, Deed};

/// Libraries taken from one list, the first named.
// ponytail: one that is dropped from the list later stays known as used.
const LIBRARIES: usize = 40;
/// The largest list that is read.
const LARGEST: u64 = 512 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Project {
    /// The same on every computer, and tells nobody where the repository is.
    pub(crate) id: String,
    pub(crate) name: String,
}

fn id_of(parts: &[&str]) -> String {
    let mut told = Sha256::new();
    for part in parts {
        told.update(part.as_bytes());
        told.update([0]);
    }
    let mut bytes = [0; 16];
    bytes.copy_from_slice(&told.finalize()[..16]);
    uuid::Builder::from_random_bytes(bytes)
        .into_uuid()
        .to_string()
}

/// The folder git keeps the repository's settings in, also for a second working copy.
fn git_dir(root: &Path) -> Option<PathBuf> {
    let at = root
        .ancestors()
        .map(|d| d.join(".git"))
        .find(|d| d.exists())?;
    if at.is_dir() {
        return Some(at);
    }
    let text = std::fs::read_to_string(&at).ok()?;
    let own = at.parent()?.join(text.strip_prefix("gitdir:")?.trim());
    match std::fs::read_to_string(own.join("commondir")) {
        Ok(common) => Some(own.join(common.trim())),
        Err(_) => Some(own),
    }
}

/// `github.com/owner/name` out of the ways git writes an address, without who signs in to it.
fn address(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let rest = match url.split_once("://") {
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("file") => return None,
        Some((_, rest)) => rest.to_owned(),
        // git@github.com:owner/name
        None => {
            let (host, path) = url.split_once(':')?;
            // C:\folder is no address.
            if host.len() < 2 || host.contains('/') {
                return None;
            }
            format!("{host}/{path}")
        }
    };
    let rest = match rest.split_once('/') {
        Some((host, path)) => format!("{}/{path}", host.rsplit('@').next()?),
        None => return None,
    };
    let rest = rest.strip_suffix(".git").unwrap_or(&rest);
    Some(rest.to_lowercase())
}

fn origin(config: &str) -> Option<String> {
    let mut inside = false;
    config.lines().map(str::trim).find_map(|line| {
        if line.starts_with('[') {
            inside = line == "[remote \"origin\"]";
        }
        let (key, value) = line.split_once('=')?;
        (inside && key.trim() == "url")
            .then(|| address(value))
            .flatten()
    })
}

/// The project at `root`.
pub(crate) fn of(root: &str) -> Project {
    let folder = Path::new(root);
    let own = folder.file_name().map_or_else(
        || "project".to_owned(),
        |n| n.to_string_lossy().into_owned(),
    );
    let known = git_dir(folder)
        .and_then(|dir| std::fs::read_to_string(dir.join("config")).ok())
        .and_then(|config| origin(&config));
    match known {
        Some(address) => Project {
            id: id_of(&["project", &address]),
            name: address.rsplit('/').next().unwrap_or(&own).to_owned(),
        },
        // Nothing says it is the same one elsewhere, so it is this computer's.
        None => Project {
            id: id_of(&["folder", &state::dir(root).to_string_lossy(), &device()]),
            name: own,
        },
    }
}

/// A name for this computer that no other has.
fn device() -> String {
    let file = state::dir(CODE_ROOT).join("device");
    if let Ok(id) = std::fs::read_to_string(&file) {
        return id;
    }
    let id = uuid::Uuid::new_v4().to_string();
    let _ = std::fs::create_dir_all(state::dir(CODE_ROOT));
    if let Err(e) = std::fs::write(&file, &id) {
        log::warn!("[memory] this computer has no name of its own: {e}");
    }
    id
}

/// How a note of work in it begins, in the memory of all projects.
pub(crate) fn heading(project: &Project) -> String {
    format!("In {}:", project.name)
}

/// What is told to the memory of all projects when `fact` is kept in the memory of this one.
fn told(project: &Project, fact: Brought, whose: Option<Known>) -> Vec<Deed> {
    let mut known = vec![Known {
        id: project.id.clone(),
        kind: "project".to_owned(),
        names: vec![project.name.clone()],
        is: None,
    }];
    let mut deeds = Vec::new();
    let about = match (&fact.new.about, whose) {
        (About::Known(_), Some(part)) => {
            deeds.push(Deed::Keep {
                fact: Box::new(Brought {
                    id: id_of(&["part", &project.id, &part.id]),
                    new: New {
                        about: About::Known(part.id.clone()),
                        of: None,
                        slot: Some("part_of".to_owned()),
                        value: project.name.clone(),
                        text: format!("{} is part of {}", part.names[0], project.name),
                        source: Source::Inferred,
                        began: fact.new.began,
                        ended: None,
                        learned: fact.new.learned,
                        evidence: None,
                    },
                }),
            });
            let id = part.id.clone();
            known.push(part);
            About::Known(id)
        }
        _ => About::Known(project.id.clone()),
    };
    deeds.insert(0, Deed::Meet { known });
    deeds.push(Deed::Keep {
        fact: Box::new(Brought {
            new: New {
                about,
                of: None,
                ..fact.new
            },
            id: fact.id,
        }),
    });
    deeds
}

/// Tells the memory of all projects what this one's holds under `id`.
pub(crate) async fn share(root: &str, id: &str) {
    let id = id.to_owned();
    let found = stores::look(root, move |m| {
        let Some(fact) = m.one(&id)? else {
            return Ok(None);
        };
        let whose = match &fact.new.about {
            About::Known(who) => m.known(who)?,
            _ => None,
        };
        Ok(Some((fact, whose)))
    })
    .await;
    if let Some((fact, whose)) = found {
        tell(told(&of(root), fact, whose)).await;
    }
}

async fn tell(deeds: Vec<Deed>) {
    if let Err(why) = stores::with(CODE_ROOT, move |m| m.tell(&deeds)).await {
        log::warn!("[memory] the memory of all projects was not told: {why}");
    }
}

/// Notes a finished turn in the memory of all projects: what was asked, which files, what came of it. Never code.
pub(crate) async fn share_note(
    root: &str,
    thread: Option<&str>,
    asked: &str,
    touched: Option<&str>,
    result: &str,
) {
    let mut said = heading(&of(root));
    if let Some(touched) = touched {
        said = format!("{said} {touched}.");
    }
    let result = without_code(result);
    if asked.is_empty() && touched.is_none() && result.is_empty() {
        return;
    }
    tell(vec![Deed::Note {
        thread: thread.map(str::to_owned),
        asked: without_code(asked),
        result: format!("{said} {result}"),
    }])
    .await;
}

/// `text` without its blocks of code.
fn without_code(text: &str) -> String {
    let mut inside = false;
    let kept: Vec<&str> = text
        .lines()
        .filter(|line| {
            let fence =
                line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
            inside ^= fence;
            !fence && !inside
        })
        .collect();
    kept.join("\n").trim().to_owned()
}

/// The libraries a project's own lists name.
fn libraries(root: &Path) -> Vec<(String, &'static str)> {
    let read = |name: &str| {
        let file = root.join(name);
        let small = std::fs::metadata(&file).is_ok_and(|m| m.is_file() && m.len() <= LARGEST);
        small.then(|| std::fs::read_to_string(&file).ok()).flatten()
    };
    let mut found = Vec::new();
    if let Some(list) = read("package.json").and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        let names = list["dependencies"].as_object().into_iter().flatten();
        found.extend(
            names
                .map(|(name, _)| (name.clone(), "package.json"))
                .take(LIBRARIES),
        );
    }
    if let Some(text) = read("Cargo.toml") {
        let mut inside = false;
        let names = text.lines().filter_map(|line| {
            if line.starts_with('[') {
                inside = matches!(line.trim(), "[dependencies]" | "[workspace.dependencies]");
                return None;
            }
            let (name, rest) = line.split_once('=')?;
            // A path is a part of the project itself.
            (inside && !rest.contains("path")).then(|| {
                let name = name.trim().trim_matches('"');
                name.split('.').next().unwrap_or(name).to_owned()
            })
        });
        found.extend(names.map(|name| (name, "Cargo.toml")).take(LIBRARIES));
    }
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_@/.".contains(c);
    found.retain(|(name, _)| (1..=100).contains(&name.len()) && name.chars().all(plain));
    found
}

/// When a conversation begins: what this project already knew goes into the memory of all of them, with what it is
/// built with. Once for each while the program runs.
pub(crate) async fn catch_up(root: &str) {
    static DONE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
    if !state_snapshot(root).await.enabled
        || !DONE
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(root.to_owned())
    {
        return;
    }
    let project = of(root);
    let (known, facts) = stores::look(root, crate::facts::Memory::all).await;
    // Only what is not there yet, so that a start costs nothing.
    let ids: Vec<String> = facts.iter().map(|f| f.id.clone()).collect();
    let here = stores::look(CODE_ROOT, move |m| {
        ids.iter()
            .map(|id| Ok(m.one(id)?.map(|f| f.id)))
            .collect::<Result<Vec<_>, _>>()
    })
    .await;
    let here: HashSet<String> = here.into_iter().flatten().collect();
    for fact in facts.into_iter().filter(|f| !here.contains(&f.id)) {
        let whose = match &fact.new.about {
            About::Known(who) => known.iter().find(|k| k.id == *who).cloned(),
            _ => None,
        };
        tell(told(&project, fact, whose)).await;
    }
    let uses: Vec<Brought> = libraries(Path::new(root))
        .into_iter()
        .map(|(name, list)| Brought {
            id: id_of(&["uses", &project.id, &name]),
            new: New {
                about: About::Known(project.id.clone()),
                of: None,
                slot: Some("uses".to_owned()),
                text: format!("{} uses {name}", project.name),
                value: name,
                source: Source::Seen,
                began: None,
                ended: None,
                learned: None,
                evidence: Some(list.to_owned()),
            },
        })
        .collect();
    let one = uses.first().map(|f| f.id.clone()).unwrap_or_default();
    let last = uses.last().map(|f| f.id.clone()).unwrap_or_default();
    let same = stores::look(CODE_ROOT, move |m| {
        Ok(m.one(&one)?.is_some() && m.one(&last)?.is_some())
    })
    .await;
    if !same && !uses.is_empty() {
        let mut deeds = vec![Deed::Meet {
            known: vec![Known {
                id: project.id.clone(),
                kind: "project".to_owned(),
                names: vec![project.name.clone()],
                is: None,
            }],
        }];
        deeds.extend(uses.into_iter().map(|fact| Deed::Keep {
            fact: Box::new(fact),
        }));
        tell(deeds).await;
    }
}

/// All that the memory of all projects has of this one goes.
pub(crate) async fn leave(root: &str) {
    if !stores::exists(CODE_ROOT) {
        return;
    }
    let project = of(root);
    let note = heading(&project);
    tell(vec![Deed::Leave {
        id: project.id,
        note,
    }])
    .await;
}

/// Whether what a model wants kept is about the program it works on, and not about someone's life.
pub(crate) fn is_code(new: &New) -> bool {
    let kind = match &new.about {
        About::Named { kind, .. } => kind.as_str(),
        _ => return false,
    };
    ["project", "part", "problem"].contains(&kind)
        || (!["person", "pet"].contains(&kind)
            && new
                .slot
                .as_deref()
                .and_then(slots::find)
                .is_some_and(slots::Slot::of_code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_repository_is_one_project_however_its_address_is_written() {
        for url in [
            "https://github.com/Ada/Kiosk.git",
            "https://ada:token123@github.com/ada/kiosk",
            "git@github.com:ada/kiosk.git",
            "ssh://git@github.com/ada/kiosk/",
        ] {
            assert_eq!(
                address(url).as_deref(),
                Some("github.com/ada/kiosk"),
                "{url}"
            );
        }
        for local in ["C:\\work\\kiosk", "../kiosk", "file:///srv/kiosk"] {
            assert_eq!(address(local), None, "{local}");
        }
        let config = "[core]\n\tbare = false\n[remote \"other\"]\n\turl = https://x.dev/a/b\n[remote \"origin\"]\n\turl = https://github.com/ada/kiosk.git\n";
        assert_eq!(origin(config).as_deref(), Some("github.com/ada/kiosk"));
    }

    #[test]
    fn code_is_left_out_of_a_note() {
        assert_eq!(
            without_code("Done.\n```rust\nlet key = 1;\n```\nIt retries now."),
            "Done.\nIt retries now."
        );
        assert_eq!(without_code("```\nnever closed"), "");
    }
}
