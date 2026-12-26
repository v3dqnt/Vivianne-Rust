//! What is kept: the reviewer the developer chose, which thread opened which pull request, and the reviews that
//! finished. One small JSON file each, under `~/.viv/agent/reviews/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize, de::DeserializeOwned};

use super::author::PullRef;
use super::findings::Finding;

/// The model that reviews.
pub use crate::source_control::settings::Pick as Reviewer;

/// The reviewer's settings as they hold in a project (all projects, or that project's own).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Settings {
    pub reviewer: Option<Reviewer>,
    /// Review a pull request as soon as one of the agent's threads opens it.
    pub automatic: bool,
    pub thread: crate::source_control::settings::ReviewThread,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Findings(Vec<Finding>),
    Failed(String),
}

/// The last review of one pull request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Review {
    /// The commit that was reviewed.
    pub head: String,
    pub reviewer: Reviewer,
    pub thread: String,
    /// Seconds since 1970.
    pub at: u64,
    /// Changed files the reviewer was not shown.
    #[serde(default)]
    pub left_out: Vec<String>,
    /// For a review of the working tree: each file's diff as it was reviewed, by path (a fingerprint). A file whose
    /// diff has since changed makes its findings out of date. Empty for a pull request.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
    pub outcome: Outcome,
}

/// Keeps one writer at a time within the app.
static WRITING: Mutex<()> = Mutex::new(());

fn folder() -> Option<PathBuf> {
    vivianne_ai::paths::viv_home()
        .ok()
        .map(|home| home.join("agent").join("reviews"))
}

fn read<T: DeserializeOwned + Default>(dir: &Path, file: &str) -> T {
    std::fs::read_to_string(dir.join(file))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write<T: Serialize>(dir: &Path, file: &str, value: &T) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    let aside = dir.join(format!("{file}.tmp"));
    std::fs::write(&aside, text)
        .and_then(|()| std::fs::rename(&aside, dir.join(file)))
        .map_err(|e| e.to_string())
}

/// The repository name of a review of a folder's uncommitted changes rather than of a pull request.
pub const LOCAL: &str = "local:";

/// The file a pull request's review is kept in: working-tree reviews are apart, so `reviews.json` keeps its format.
fn file_of(pull: &PullRef) -> &'static str {
    if pull.repo.starts_with(LOCAL) {
        "local.json"
    } else {
        "reviews.json"
    }
}

/// Reviews of working trees kept at most: the oldest go first.
const MOST_LOCAL: usize = 40;

fn key(pull: &PullRef) -> String {
    format!("{}#{}", pull.repo.to_ascii_lowercase(), pull.number)
}

#[must_use]
pub fn settings(project: &Path) -> Settings {
    let held = crate::source_control::settings::effective(project);
    Settings {
        reviewer: held.reviewer,
        automatic: held.automatic_review,
        thread: held.review_thread,
    }
}

/// Saves them where they come from: the project's own settings if it has any, else those of all projects.
///
/// # Errors
/// It cannot be written.
pub fn set_settings(project: &Path, settings: &Settings) -> Result<(), String> {
    use crate::source_control::settings as held;
    let key = held::project_key(project);
    let own = held::load()
        .projects
        .get(&key)
        .is_some_and(|l| l.reviewer.is_some() || l.automatic_review.is_some());
    held::update(own.then_some(key.as_str()), |layer| {
        layer.reviewer.clone_from(&settings.reviewer);
        layer.automatic_review = Some(settings.automatic);
    })
}

fn put<T: Serialize + DeserializeOwned>(
    dir: &Path,
    file: &str,
    pull: &PullRef,
    value: T,
) -> Result<(), String> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all: BTreeMap<String, T> = read(dir, file);
    all.insert(key(pull), value);
    write(dir, file, &all)
}

fn get<T: DeserializeOwned>(dir: &Path, file: &str, pull: &PullRef) -> Option<T> {
    read::<BTreeMap<String, T>>(dir, file).remove(&key(pull))
}

/// The thread saved as the one that opened `pull`.
#[must_use]
pub fn link(pull: &PullRef) -> Option<String> {
    get(&folder()?, "links.json", pull)
}

/// The newest pull request each thread opened.
#[must_use]
pub fn opened_by_threads() -> BTreeMap<String, PullRef> {
    let Some(dir) = folder() else {
        return BTreeMap::new();
    };
    let mut found: BTreeMap<String, PullRef> = BTreeMap::new();
    for (key, thread) in read::<BTreeMap<String, String>>(&dir, "links.json") {
        let Some((repo, Ok(number))) = key.rsplit_once('#').map(|(r, n)| (r, n.parse())) else {
            continue;
        };
        let newer = found.get(&thread).is_none_or(|had| had.number < number);
        if newer {
            let pull = PullRef {
                repo: repo.to_owned(),
                number,
            };
            found.insert(thread, pull);
        }
    }
    found
}

/// # Errors
/// It cannot be written.
pub fn set_link(pull: &PullRef, thread: &str) -> Result<(), String> {
    put(
        &folder().ok_or("There is no home folder.")?,
        "links.json",
        pull,
        thread.to_owned(),
    )
}

#[must_use]
pub fn review(pull: &PullRef) -> Option<Review> {
    get(&folder()?, file_of(pull), pull)
}

pub(super) fn set_review(pull: &PullRef, review: Review) -> Result<(), String> {
    let dir = folder().ok_or("There is no home folder.")?;
    put(&dir, file_of(pull), pull, review)?;
    if file_of(pull) == "local.json" {
        trim_local(&dir)?;
    }
    Ok(())
}

/// Keeps the newest [`MOST_LOCAL`] working-tree reviews.
fn trim_local(dir: &Path) -> Result<(), String> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all: BTreeMap<String, Review> = read(dir, "local.json");
    if all.len() <= MOST_LOCAL {
        return Ok(());
    }
    let mut by_age: Vec<(u64, String)> = all.iter().map(|(k, r)| (r.at, k.clone())).collect();
    by_age.sort();
    for (_, old) in by_age.into_iter().take(all.len() - MOST_LOCAL) {
        all.remove(&old);
    }
    write(dir, "local.json", &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_are_kept_by_repository_and_number_whatever_the_case() {
        let dir =
            std::env::temp_dir().join(format!("viv-review-{}", uuid::Uuid::new_v4().simple()));
        let pull = PullRef {
            repo: "Me/App".into(),
            number: 4,
        };
        put(&dir, "links.json", &pull, "t1".to_owned()).unwrap();
        put(
            &dir,
            "links.json",
            &PullRef {
                number: 5,
                ..pull.clone()
            },
            "t2".to_owned(),
        )
        .unwrap();
        assert_eq!(
            get::<String>(
                &dir,
                "links.json",
                &PullRef {
                    repo: "me/app".into(),
                    number: 4
                }
            )
            .as_deref(),
            Some("t1")
        );
        assert_eq!(
            get::<String>(&dir, "links.json", &PullRef { number: 6, ..pull }),
            None
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
