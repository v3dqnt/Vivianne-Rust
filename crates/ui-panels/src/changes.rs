//! The open file's changes on the Files page: whether it is merged, and its diff, red and green, against the last
//! commit or against the main branch.

use std::path::PathBuf;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::DiffState;
use gpui_kit::component::{Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, Entity, SharedString, div, px};
use vivianne_tools::git::diff::{self, Kind};
use vivianne_tools::git::file::{FileState, Standing};
use vivianne_tools::open_apps::OpenApp;

use super::git::Snapshot;
use crate::diff_view::diff_view;
use crate::theme::{self, color};

/// Which view of the file is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    File,
    /// Against the last commit.
    Changes,
    /// Against where this branch left the main one.
    Branch,
}

/// Reads what git says about the folder off the UI thread (R2.1) and hands it to `view`.
pub fn read_marks<V: 'static>(
    root: PathBuf,
    cx: &mut Context<V>,
    got: impl FnOnce(&mut V, Snapshot, &mut Context<V>) + 'static,
) {
    let view = cx.entity().downgrade();
    crate::backend::run(
        cx,
        async move {
            tokio::task::spawn_blocking(move || Snapshot::read(&root))
                .await
                .unwrap_or_default()
        },
        move |git, cx| {
            view.update(cx, |view, cx| got(view, git, cx)).ok();
        },
    );
}

/// Looks for the apps a file can be opened in off the UI thread: it searches the whole path.
pub fn find_apps<V: 'static>(
    cx: &mut Context<V>,
    got: impl FnOnce(&mut V, Vec<OpenApp>, &mut Context<V>) + 'static,
) {
    let view = cx.entity().downgrade();
    crate::backend::run(
        cx,
        async {
            tokio::task::spawn_blocking(vivianne_tools::open_apps::list)
                .await
                .unwrap_or_default()
        },
        move |apps, cx| {
            view.update(cx, |view, cx| got(view, apps, cx)).ok();
        },
    );
}

/// Lines added and removed by a unified diff.
pub fn counts(patch: &str) -> (usize, usize) {
    diff::parse(patch)
        .iter()
        .fold((0, 0), |(added, removed), line| match line.kind {
            Kind::Add => (added + 1, removed),
            Kind::Del => (added, removed + 1),
            Kind::Ctx | Kind::Hunk => (added, removed),
        })
}

/// What is said of the file, and the colour it is said in.
pub fn standing(state: &FileState) -> (String, u32) {
    let p = theme::palette();
    let main = state
        .main
        .as_deref()
        .map_or("main", |m| m.trim_start_matches("origin/"));
    let main = if main == "HEAD" { "main" } else { main };
    match state.standing {
        Standing::Untracked => ("Not in git".to_owned(), p.ink_subtle),
        Standing::New => ("New, not committed".to_owned(), p.warning),
        Standing::Uncommitted => ("Not committed".to_owned(), p.warning),
        Standing::Unmerged => (format!("Not merged into {main}"), p.accent_text),
        Standing::Merged if state.main.is_some() => (format!("Merged into {main}"), p.success),
        Standing::Merged => ("Committed".to_owned(), p.success),
    }
}

/// The diff to draw for a view, when there is one the Kit can read.
pub fn diff_of(state: &FileState, shown: Shown, cx: &mut App) -> Option<Entity<DiffState>> {
    let patch = match shown {
        Shown::File => return None,
        Shown::Changes => &state.uncommitted,
        Shown::Branch => &state.branch,
    };
    diff_view(patch, cx)
}

pub fn chip(state: &FileState) -> Div {
    let (said, hue) = standing(state);
    div()
        .flex_none()
        .px(px(8.0))
        .py(px(1.0))
        .rounded(px(theme::RADIUS_TAB))
        .border_1()
        .border_color(color(hue))
        .text_size(theme::rem(theme::TEXT_XS))
        .text_color(color(hue))
        .child(said)
}

/// File, Changes and Branch, only those that have something to show; nothing when there is only the file.
pub fn switch<V: 'static>(
    state: &FileState,
    shown: Shown,
    pick: impl Fn(&mut V, Shown, &mut Context<V>) + Clone + 'static,
    cx: &mut Context<V>,
) -> Option<AnyElement> {
    let tab = |id: &'static str, label: &str, patch: Option<&str>, this: Shown| {
        let said: SharedString = match patch.map(counts) {
            Some((added, removed)) => format!("{label} +{added} \u{2212}{removed}").into(),
            None => label.to_owned().into(),
        };
        (id, said, this)
    };
    let mut tabs = vec![tab("shown-file", "File", None, Shown::File)];
    if !state.uncommitted.is_empty() {
        tabs.push(tab(
            "shown-changes",
            "Changes",
            Some(&state.uncommitted),
            Shown::Changes,
        ));
    }
    // The same as Changes when nothing has been committed on this branch.
    if !state.branch.is_empty() && state.branch != state.uncommitted {
        tabs.push(tab(
            "shown-branch",
            "Branch",
            Some(&state.branch),
            Shown::Branch,
        ));
    }
    if tabs.len() == 1 {
        return None;
    }
    Some(
        div()
            .flex()
            .flex_none()
            .gap(px(2.0))
            .children(tabs.into_iter().map(|(id, said, this)| {
                let pick = pick.clone();
                Button::new(id)
                    .ghost()
                    .xsmall()
                    .label(said)
                    .selected(shown == this)
                    .on_click(cx.listener(move |view, _, _, cx| pick(view, this, cx)))
            }))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::counts;

    #[test]
    fn a_diffs_added_and_removed_lines_are_counted_without_its_headers() {
        let patch =
            "diff --git a/a b/a\n--- a/a\n+++ b/a\n@@ -1,3 +1,3 @@\n one\n-two\n+TWO\n+three\n";
        assert_eq!(counts(patch), (2, 1));
        assert_eq!(counts(""), (0, 0));
    }
}
