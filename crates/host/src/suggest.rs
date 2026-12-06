//! Words written from changes by the model the thread uses: a commit's message, or a pull request's title and body.
//! The one place that asks, so every box says it the same way.

use vivianne_runtime::source_control;
use vivianne_tools::git;

/// A title and a body: for the working tree's changes, or with `pr` for the branch's commits (`base` is the branch it
/// goes into, `branch` the title to fall back on).
///
/// # Errors
/// Nothing to write about, no model chosen, or services that did not start.
pub async fn message(
    root: &str,
    pr: bool,
    base: &str,
    branch: &str,
) -> Result<(String, String), String> {
    let events = crate::services::get().map(|s| s.events.clone());
    let input = git::suggest_input(root, pr, Some(base)).await?;
    let settings = source_control::settings::effective(std::path::Path::new(root));
    let model = source_control::writing::model(&settings)?;
    let system = format!(
        "{}{}",
        input.system,
        source_control::writing::guidance(root, &settings, pr).await
    );
    let events = events.ok_or("The background services did not start.")?;
    let reply =
        vivianne_ai::ai::completion::complete_background(&events, &model, &system, &input.user)
            .await?;
    Ok(git::parse_suggestion(&reply, input.is_pr, branch))
}
