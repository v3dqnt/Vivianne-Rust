//! Words written from changes by the model the thread uses: a commit's message, or a pull request's title and body.
//! The one place that asks, so the commit box on the Changes page and the pull request box in Git say it the same way.

use gpui_kit::App;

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
    crate::backend::run(cx, async move { vivianne_host::suggest::message(&root, pr, &base, &branch).await }, done);
}
