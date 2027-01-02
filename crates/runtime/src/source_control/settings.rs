//! Source control settings, for all projects or for one. A project holds only what it overrides. Kept in the user's
//! own folder, never read from the repository, which others write to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};

/// A model picked for a job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pick {
    pub provider: String,
    pub model: String,
}

/// Which conversation a review runs in, and so where its findings go back to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ReviewThread {
    /// The one that opened the pull request.
    #[default]
    Author,
    /// A new thread in the project.
    New,
}

/// How commit messages and pull request text are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Writing {
    /// Like the project's own history.
    #[default]
    Conventions,
    Plain,
}

/// One layer of settings; what is unset is taken from the layer below.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remove_agent_credits: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writing: Option<Writing>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_templates: Option<bool>,
    /// The model that writes commit messages and pull request text; unset is the app's default model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writer: Option<Option<Pick>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewer: Option<Pick>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automatic_review: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_thread: Option<ReviewThread>,
    /// Whether Vivianne asks GitHub anything for the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub github: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_guides: Option<bool>,
}

/// The settings that hold for a project.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct Effective {
    pub remove_agent_credits: bool,
    pub writing: Writing,
    pub follow_templates: bool,
    pub writer: Option<Pick>,
    pub reviewer: Option<Pick>,
    pub automatic_review: bool,
    pub review_thread: ReviewThread,
    pub github: bool,
    pub review_guides: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct All {
    #[serde(default)]
    pub all: Layer,
    #[serde(default)]
    pub projects: BTreeMap<String, Layer>,
}

impl All {
    #[must_use]
    pub fn effective(&self, project: &str) -> Effective {
        let own = self.projects.get(project);
        macro_rules! pick {
            ($field:ident) => {
                own.and_then(|l| l.$field.clone())
                    .or_else(|| self.all.$field.clone())
            };
        }
        Effective {
            remove_agent_credits: pick!(remove_agent_credits).unwrap_or(false),
            writing: pick!(writing).unwrap_or_default(),
            follow_templates: pick!(follow_templates).unwrap_or(true),
            writer: pick!(writer).flatten(),
            reviewer: pick!(reviewer),
            automatic_review: pick!(automatic_review).unwrap_or(false),
            review_thread: pick!(review_thread).unwrap_or_default(),
            github: pick!(github).unwrap_or(true),
            review_guides: pick!(review_guides).unwrap_or(false),
        }
    }

    /// Changes the layer of `project`, or of all projects. A project that overrides nothing is forgotten.
    pub fn change(&mut self, project: Option<&str>, change: impl FnOnce(&mut Layer)) {
        match project {
            None => change(&mut self.all),
            Some(key) => {
                let layer = self.projects.entry(key.to_owned()).or_default();
                change(layer);
                if *layer == Layer::default() {
                    self.projects.remove(key);
                }
            }
        }
    }
}

/// The key a project's settings are kept under: its id in the projects list, else its folder written one way.
#[must_use]
pub fn project_key(folder: &Path) -> String {
    let wanted = normal(folder);
    crate::projects::list()
        .into_iter()
        .find(|p| {
            p.path
                .as_deref()
                .is_some_and(|path| normal(Path::new(path)) == wanted)
        })
        .map_or(wanted, |p| p.id)
}

fn normal(folder: &Path) -> String {
    let said = folder.to_string_lossy().replace('\\', "/");
    let said = said.trim_end_matches('/');
    if cfg!(windows) {
        said.to_lowercase()
    } else {
        said.to_owned()
    }
}

static WRITING: Mutex<()> = Mutex::new(());

fn file() -> Option<PathBuf> {
    vivianne_ai::paths::viv_home()
        .ok()
        .map(|home| home.join("agent").join("source-control.json"))
}

#[must_use]
pub fn load() -> All {
    file()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The settings that hold in `folder`.
#[must_use]
pub fn effective(folder: &Path) -> Effective {
    load().effective(&project_key(folder))
}

/// # Errors
/// GitHub is turned off for the project in `folder`.
pub fn github_allowed(folder: &Path) -> Result<(), String> {
    if effective(folder).github {
        Ok(())
    } else {
        Err("GitHub is turned off for this project in Settings > Source control.".to_owned())
    }
}

/// Changes the settings of one project, or of all.
///
/// # Errors
/// The file cannot be written.
pub fn update(project: Option<&str>, change: impl FnOnce(&mut Layer)) -> Result<(), String> {
    update_in(
        &file().ok_or("There is no home folder to keep settings in.")?,
        project,
        change,
    )
}

pub(crate) fn update_in(
    path: &Path,
    project: Option<&str>,
    change: impl FnOnce(&mut Layer),
) -> Result<(), String> {
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut all: All = crate::damaged::read_to_change(path)?;
    all.change(project, change);
    vivianne_ai::paths::write_json_atomic(path, &all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_overrides_only_what_it_sets_and_is_forgotten_when_it_sets_nothing() {
        let mut all = All::default();
        assert!(all.effective("a").follow_templates && !all.effective("a").remove_agent_credits);
        assert!(all.effective("a").github && !all.effective("a").review_guides);
        all.change(None, |l| l.remove_agent_credits = Some(true));
        all.change(Some("a"), |l| l.writing = Some(Writing::Plain));
        let a = all.effective("a");
        assert!(a.remove_agent_credits && a.writing == Writing::Plain);
        assert_eq!(all.effective("b").writing, Writing::Conventions);
        all.change(Some("a"), |l| l.remove_agent_credits = Some(false));
        assert!(
            !all.effective("a").remove_agent_credits && all.effective("b").remove_agent_credits
        );
        all.change(Some("a"), |l| *l = Layer::default());
        assert!(all.projects.is_empty());
    }

    #[test]
    #[allow(clippy::semicolon_if_nothing_returned)]
    fn a_project_may_say_no_writer_model_where_all_projects_have_one() {
        let mut all = All::default();
        all.change(None, |l| {
            l.writer = Some(Some(Pick {
                provider: "p".into(),
                model: "m".into(),
            }))
        });
        all.change(Some("a"), |l| l.writer = Some(None));
        assert_eq!(all.effective("a").writer, None);
        assert!(all.effective("b").writer.is_some());
    }
}
