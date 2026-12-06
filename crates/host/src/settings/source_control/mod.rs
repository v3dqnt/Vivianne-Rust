//! Settings, Source control: how commits and pull requests are written, merged and reviewed, for all projects or for
//! one, and the Linear account. Diff preferences are in `saved::diff_prefs`.

use serde::Serialize;
use vivianne_runtime::source_control::settings as store;
use vivianne_tools::connections::linear;

pub use store::{Pick, ReviewThread, Writing, project_key};

pub mod tools;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProjectChoice {
    pub key: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub projects: Vec<ProjectChoice>,
    /// The project shown has settings of its own.
    pub overrides: bool,
    pub remove_agent_credits: bool,
    pub writing: Writing,
    pub follow_templates: bool,
    /// Unset is the app's default model.
    pub writer: Option<Pick>,
    pub reviewer: Option<Pick>,
    pub automatic_review: bool,
    pub review_thread: ReviewThread,
    pub github: bool,
    pub review_guides: bool,
}

fn page_of(all: &store::All, project: Option<&str>, projects: Vec<ProjectChoice>) -> Page {
    // No project has the empty key, so it reads what holds for all.
    let held = all.effective(project.unwrap_or_default());
    Page {
        projects,
        overrides: project.is_some_and(|key| all.projects.contains_key(key)),
        remove_agent_credits: held.remove_agent_credits,
        writing: held.writing,
        follow_templates: held.follow_templates,
        writer: held.writer,
        reviewer: held.reviewer,
        automatic_review: held.automatic_review,
        review_thread: held.review_thread,
        github: held.github,
        review_guides: held.review_guides,
    }
}

/// The settings that hold for `project` (a key from `projects`), or for all projects.
#[must_use]
pub fn page(project: Option<&str>) -> Page {
    let projects = vivianne_runtime::projects::list()
        .into_iter()
        .filter_map(|project| {
            let path = project.path?;
            Some(ProjectChoice {
                key: project_key(std::path::Path::new(&path)),
                name: project.name,
            })
        })
        .collect();
    page_of(&store::load(), project, projects)
}

fn flip(layer: &mut store::Layer, which: &str, on: bool) -> bool {
    let field = match which {
        "removeAgentCredits" => &mut layer.remove_agent_credits,
        "followTemplates" => &mut layer.follow_templates,
        "automaticReview" => &mut layer.automatic_review,
        "github" => &mut layer.github,
        "reviewGuides" => &mut layer.review_guides,
        _ => return false,
    };
    *field = Some(on);
    true
}

/// # Errors
/// No switch with that name, or the file cannot be written.
pub fn set_switch(project: Option<&str>, which: &str, on: bool) -> Result<(), String> {
    if !flip(&mut store::Layer::default(), which, on) {
        return Err(format!("There is no source control switch called {which}."));
    }
    store::update(project, |layer| {
        flip(layer, which, on);
    })
}

fn named<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    serde_json::from_value(serde_json::Value::String(text.to_owned()))
        .map_err(|_| format!("{text} is not a choice."))
}

/// `conventions` or `plain`.
///
/// # Errors
/// Another word, or the file cannot be written.
pub fn set_writing(project: Option<&str>, writing: &str) -> Result<(), String> {
    let writing: Writing = named(writing)?;
    store::update(project, |layer| layer.writing = Some(writing))
}

/// `author` or `new`.
///
/// # Errors
/// Another word, or the file cannot be written.
pub fn set_review_thread(project: Option<&str>, thread: &str) -> Result<(), String> {
    let thread: ReviewThread = named(thread)?;
    store::update(project, |layer| layer.review_thread = Some(thread))
}

/// The model that writes commit messages and pull request text; none is the app's default model.
///
/// # Errors
/// The file cannot be written.
pub fn set_writer(project: Option<&str>, pick: Option<Pick>) -> Result<(), String> {
    store::update(project, |layer| layer.writer = Some(pick))
}

/// # Errors
/// The file cannot be written.
pub fn set_reviewer(project: Option<&str>, pick: Pick) -> Result<(), String> {
    store::update(project, |layer| layer.reviewer = Some(pick))
}

/// Makes a project the same as all projects again.
///
/// # Errors
/// The file cannot be written.
pub fn reset(project: &str) -> Result<(), String> {
    store::update(Some(project), |layer| *layer = store::Layer::default())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Model {
    pub provider: String,
    pub model: String,
    /// A reviewer must be able to call tools to read the surrounding code.
    pub tools: bool,
}

/// Every model that could write or review.
pub async fn models() -> Vec<Model> {
    vivianne_ai::host::discover_models(false)
        .await
        .into_iter()
        .filter(|m| !m.is_image_model && !m.is_audio_model)
        .map(|m| Model {
            provider: m.provider,
            model: m.id,
            tools: m.supports_tools != Some(false),
        })
        .collect()
}

/// Who the Linear key signs in as, when there is one.
pub async fn linear_account() -> Option<String> {
    linear::account().await
}

/// Checks the key and keeps it in the key store. The name it signs in as.
///
/// # Errors
/// A key Linear refuses, or one that cannot be kept.
pub async fn connect_linear(key: String) -> Result<String, String> {
    linear::connect(key).await
}

pub async fn disconnect_linear() {
    linear::disconnect().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_shows_what_it_overrides_and_the_rest_from_all() {
        let mut all = store::All::default();
        all.change(None, |l| l.review_guides = Some(true));
        all.change(Some("a"), |l| {
            flip(l, "github", false);
        });
        let own = page_of(&all, Some("a"), Vec::new());
        assert!(own.overrides && !own.github && own.review_guides);
        let every = page_of(&all, None, Vec::new());
        assert!(!every.overrides && every.github && every.follow_templates);
    }

    #[test]
    fn choices_are_named_and_an_unknown_one_is_refused() {
        assert_eq!(named::<Writing>("plain"), Ok(Writing::Plain));
        assert_eq!(named::<ReviewThread>("new"), Ok(ReviewThread::New));
        assert!(named::<Writing>("loud").is_err());
        assert!(set_switch(None, "nothing", true).is_err());
    }
}
