//! Words written from changes by the model the thread uses: a commit's message, or a pull request's title and body.
//! The one place that asks, so the commit box on the Changes page and the pull request box in Git say it the same way.

use gpui_kit::App;
use vivianne_ai::host::ModelRef;
use vivianne_runtime::source_control;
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
            let settings = source_control::settings::effective(std::path::Path::new(&root));
            let (provider, id) = match &settings.writer {
                Some(pick) => (pick.provider.clone(), pick.model.clone()),
                None => {
                    let selection = vivianne_providers::env::selection()?;
                    (selection.provider, selection.model)
                }
            };
            let model = ModelRef {
                id: id.clone(),
                name: id,
                provider,
                ..ModelRef::default()
            };
            let system = format!("{}{}", input.system, source_control::writing::guidance(&root, &settings, pr).await);
            let events = events.ok_or("The background services did not start.")?;
            let reply = vivianne_ai::ai::completion::complete_background(
                &events,
                &model,
                &system,
                &input.user,
            )
            .await?;
            Ok::<_, String>(git::parse_suggestion(&reply, input.is_pr, &branch))
        },
        done,
    );
}
