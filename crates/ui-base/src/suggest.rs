//! Words written from changes by the model the thread uses: a commit's message, or a pull request's title and body.
//! The one place that asks, so the commit box on the Changes page and the pull request box in Git say it the same way.

use gpui_kit::App;
use vivianne_ai::host::ModelRef;
use vivianne_tools::git;

/// Asks the model for a title and a body: for the working tree's changes, or with `pr` for the branch's commits
/// (`base` is the branch it goes into, `branch` the title to fall back on). `done` hears the answer on the UI thread.
pub fn write(
    cx: &mut App,
    root: String,
    pr: bool,
    base: String,
    branch: String,
    done: impl FnOnce(Result<(String, String), String>, &mut App) + 'static,
) {
    let events = crate::backend::get().map(|b| b.events.clone());
    crate::backend::run(
        cx,
        async move {
            let input = git::suggest_input(&root, pr, Some(&base)).await?;
            let selection = vivianne_providers::env::selection()?;
            let model = ModelRef {
                id: selection.model.clone(),
                name: selection.model,
                provider: selection.provider,
                ..ModelRef::default()
            };
            let events = events.ok_or("The background services did not start.")?;
            let reply = vivianne_ai::ai::completion::complete_background(
                &events,
                &model,
                input.system,
                &input.user,
            )
            .await?;
            Ok::<_, String>(git::parse_suggestion(&reply, input.is_pr, &branch))
        },
        done,
    );
}
