//! The working tree on the Timeline: what is changed and not committed, a file at a time, with the moves on files
//! (stage, unstage, discard) and the commit. Discarding asks first; Cancel is the default.

use gpui_kit::base::Disableable as _;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, FontWeight, SharedString, Window, div, px};
use vivianne_tools::git::worktree::{self, WorkFile};
use vivianne_ui_base::counts::added_removed;
use vivianne_ui_base::error::error_text;
use vivianne_ui_base::focus::Reachable as _;
use vivianne_ui_base::motion;
use vivianne_ui_base::text::plural;
use vivianne_ui_base::tip::clipped;

use super::commits::{counts, mark, quick_actions};
use super::{ChangesPage, Selection, commit_dialog};
use crate::muted;
use crate::theme::{self, color};

/// What is done to files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Move {
    Stage,
    Unstage,
    Discard,
}

/// The paths a move names: a rename is two names, and a move on only one of them would leave the other behind.
fn paths_of(files: &[&WorkFile]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for file in files {
        for path in std::iter::once(&file.path).chain(file.old_path.as_ref()) {
            if !paths.contains(path) {
                paths.push(path.clone());
            }
        }
    }
    paths
}

/// What the question before a discard says is lost: new files are deleted from disk, the rest go back to the last
/// commit.
fn discard_detail(files: &[&WorkFile]) -> String {
    let new = files
        .iter()
        .filter(|f| f.status == 'A' && f.old_path.is_none())
        .count();
    let rest = files.len() - new;
    let mut parts = Vec::new();
    if rest > 0 {
        parts.push(format!(
            "The changes to {} will be lost.",
            plural(rest as u64, "file", "files")
        ));
    }
    if new > 0 {
        parts.push(format!(
            "{} will be deleted from the disk.",
            plural(new as u64, "new file", "new files")
        ));
    }
    parts.push("This cannot be undone.".to_owned());
    parts.join(" ")
}

impl ChangesPage {
    /// The picked working-tree file follows the tree: its diff is read again when the file changed (staged, edited),
    /// and the pick is dropped when the file has no changes left.
    pub(super) fn follow_work(&mut self, before: &[WorkFile], cx: &mut Context<Self>) {
        let Some(Selection::Work { path }) = self.selected.clone() else {
            return;
        };
        let now = self.git.work.iter().find(|f| f.path == path);
        match (before.iter().find(|f| f.path == path), now) {
            (_, None) => {
                self.selected = None;
                self.diff = None;
                self.note = None;
            }
            (was, Some(now)) if was != Some(now) => self.select(Selection::Work { path }, cx),
            _ => {}
        }
    }

    fn work_move(&mut self, label: &'static str, kind: Move, files: Vec<String>, cx: &mut Context<Self>) {
        if self.git.busy.is_some() || files.is_empty() {
            return;
        }
        self.git.busy = Some(label);
        self.git.note = None;
        cx.notify();
        let (root, view) = (self.root.clone(), cx.entity().downgrade());
        crate::backend::run(
            cx,
            async move {
                match kind {
                    Move::Stage => worktree::stage(&root, &files).await,
                    Move::Unstage => worktree::unstage(&root, &files).await,
                    Move::Discard => worktree::discard(&root, &files).await,
                }
            },
            move |answer, cx| {
                view.update(cx, |page, cx| {
                    page.git.busy = None;
                    page.git.note = answer.err();
                    // The list is read again now, not at the next tick.
                    page.git.reading = false;
                    page.read_git(cx);
                    cx.notify();
                })
                .ok();
            },
        );
    }

    fn ask_discard(files: &[WorkFile], window: &mut Window, cx: &mut Context<Self>) {
        let named: Vec<&WorkFile> = files.iter().collect();
        let title = match named.as_slice() {
            [one] => format!("Discard the changes to {}?", one.path),
            many => format!("Discard the changes to {}?", plural(many.len() as u64, "file", "files")),
        };
        let (detail, paths) = (discard_detail(&named), paths_of(&named));
        vivianne_ui_base::confirm::confirm(window, cx, &title, &detail, "Discard", move |page, cx| {
            page.work_move("Discarding", Move::Discard, paths, cx);
        });
    }

    fn open_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let staged_only = worktree::any_staged(&self.git.work);
        let view = cx.entity().downgrade();
        commit_dialog::open(self.root.clone(), staged_only, window, cx, move |cx| {
            view.update(cx, |page, cx| {
                page.git.reading = false;
                page.read_git(cx);
            })
            .ok();
        });
    }

    /// The group at the top of the list, when there is something uncommitted (or a failure to say).
    pub(super) fn work_group(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = theme::palette();
        let work = &self.git.work;
        if work.is_empty() && self.git.error.is_none() {
            return None;
        }
        let conflicts = work.iter().filter(|f| f.status == 'U').count();
        let (staged, unstaged) = (
            work.iter().filter(|f| f.staged).count(),
            work.iter().filter(|f| f.unstaged).count(),
        );
        let added: u32 = work.iter().filter_map(|f| f.added).sum();
        let removed: u32 = work.iter().filter_map(|f| f.removed).sum();
        let busy = self.git.busy.is_some();
        let to_stage: Vec<String> = paths_of(&work.iter().filter(|f| f.unstaged && f.status != 'U').collect::<Vec<_>>());
        let to_unstage: Vec<String> = paths_of(&work.iter().filter(|f| f.staged).collect::<Vec<_>>());
        let all = work.clone();
        let button = |id: &'static str, label: String| Button::new(id).outline().xsmall().label(label);
        let commit_label = if staged > 0 {
            format!("Commit staged ({staged})")
        } else {
            format!("Commit all ({})", work.len())
        };
        let head = div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .px(px(8.0))
            .py(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Working tree"))
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .text_size(theme::rem(theme::TEXT_XS))
                            .text_color(color(p.ink_subtle))
                            .child(format!("{} \u{b7}", plural(work.len() as u64, "file", "files")))
                            .child(added_removed(added, removed)),
                    )
                    .children(self.git.busy.map(|what| motion::busy(format!("{what}\u{2026}")))),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.0))
                    .child(
                        button("work-stage-all", "Stage all".to_owned())
                            .disabled(unstaged == 0 || busy)
                            .tooltip(if unstaged == 0 { "Nothing left to stage" } else { "Stage every changed file" })
                            .on_click(cx.listener(move |page, _, _, cx| {
                                page.work_move("Staging", Move::Stage, to_stage.clone(), cx);
                            })),
                    )
                    .child(
                        button("work-unstage-all", "Unstage all".to_owned())
                            .disabled(staged == 0 || busy)
                            .tooltip(if staged == 0 { "Nothing is staged" } else { "Take every file out of the commit" })
                            .on_click(cx.listener(move |page, _, _, cx| {
                                page.work_move("Unstaging", Move::Unstage, to_unstage.clone(), cx);
                            })),
                    )
                    .child(
                        button("work-discard-all", "Discard all".to_owned())
                            .disabled(work.is_empty() || busy)
                            .tooltip("Throw away every change, after asking")
                            .on_click(cx.listener(move |_, _, window, cx| {
                                Self::ask_discard(&all, window, cx);
                            })),
                    )
                    .child(
                        Button::new("work-commit")
                            .primary()
                            .xsmall()
                            .label(commit_label)
                            .disabled(work.is_empty() || conflicts > 0 || busy)
                            .tooltip(if conflicts > 0 {
                                "Resolve the merge conflicts first"
                            } else if staged > 0 {
                                "Commit the staged files, with a message written from the diff"
                            } else {
                                "Commit every change, with a message written from the diff"
                            })
                            .on_click(cx.listener(|page, _, window, cx| page.open_commit(window, cx))),
                    ),
            )
            .children((conflicts > 0).then(|| {
                muted(format!(
                    "{} to resolve before committing.",
                    plural(conflicts as u64, "conflict", "conflicts")
                ))
            }))
            .children(self.git.error.clone().map(error_text))
            .children(self.git.note.clone().map(error_text));
        Some(
            div()
                .flex()
                .flex_col()
                .mb(px(6.0))
                .pb(px(4.0))
                .border_b_1()
                .border_color(color(p.hairline))
                .child(head)
                .children(work.iter().enumerate().map(|(index, file)| self.work_row(index, file, cx)))
                .into_any_element(),
        )
    }

    fn work_row(&self, index: usize, file: &WorkFile, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::palette();
        let group = SharedString::from(format!("work-group-{index}"));
        let selection = Selection::Work { path: file.path.clone() };
        let selected = self.selected.as_ref() == Some(&selection);
        let (letter, hex) = mark(file.status);
        let state = match (file.staged, file.unstaged) {
            (true, true) => Some("staged, edited since"),
            (true, false) => Some("staged"),
            _ => None,
        };
        let name = file.old_path.as_ref().map_or_else(
            || file.path.clone(),
            |old| format!("{old} \u{2192} {}", file.path),
        );
        let main = div()
            .id(("work-file", index))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(8.0))
            .pl(px(10.0))
            .pr(px(8.0))
            .py(px(4.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .cursor_pointer()
            .when(selected, |row| row.bg(color(p.surface_2)))
            .active(crate::theme::pressed)
            .reachable_list()
            .child(div().flex_none().text_color(color(hex)).child(letter))
            .child(clipped(format!("work-path-{index}"), name).flex_1())
            .children(state.map(|text| {
                div()
                    .flex_none()
                    .text_size(theme::rem(theme::TEXT_XS))
                    .text_color(color(p.ink_subtle))
                    .child(text)
            }))
            .child(counts(file.added, file.removed))
            .on_click(cx.listener(move |page, _, _, cx| page.select(selection.clone(), cx)));
        let one = [file];
        let paths = paths_of(&one);
        let busy = self.git.busy.is_some();
        let stage_button = file.unstaged.then(|| {
            let paths = paths.clone();
            Button::new(("work-stage", index))
                .ghost()
                .xsmall()
                .label(if file.status == 'U' { "Mark resolved" } else { "Stage" })
                .tooltip(if file.status == 'U' {
                    "Stage the file as it is now, to say the conflict is resolved"
                } else {
                    "Put the file in the next commit"
                })
                .disabled(busy)
                .on_click(cx.listener(move |page, _, _, cx| {
                    page.work_move("Staging", Move::Stage, paths.clone(), cx);
                }))
        });
        let unstage_button = file.staged.then(|| {
            let paths = paths.clone();
            Button::new(("work-unstage", index))
                .ghost()
                .xsmall()
                .label("Unstage")
                .disabled(busy)
                .on_click(cx.listener(move |page, _, _, cx| {
                    page.work_move("Unstaging", Move::Unstage, paths.clone(), cx);
                }))
        });
        let whole = file.clone();
        let actions = quick_actions(format!("work-actions-{index}"), group.clone())
            .children(stage_button)
            .children(unstage_button)
            .child(
                Button::new(("work-discard", index))
                    .ghost()
                    .xsmall()
                    .label("Discard")
                    .disabled(busy)
                    .on_click(cx.listener(move |_, _, window, cx| {
                        Self::ask_discard(std::slice::from_ref(&whole), window, cx);
                    })),
            );
        div()
            .id(("work-row", index))
            .relative()
            .group(group)
            .rounded(px(theme::RADIUS_CONTROL))
            .hover(|style| style.bg(color(theme::palette().surface_2)))
            .child(div().flex().child(main))
            .child(actions)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str, old: Option<&str>, status: char) -> WorkFile {
        WorkFile {
            path: path.to_owned(),
            old_path: old.map(str::to_owned),
            status,
            staged: false,
            unstaged: true,
            added: None,
            removed: None,
        }
    }

    #[test]
    fn a_rename_names_both_files_once() {
        let renamed = file("b.rs", Some("a.rs"), 'R');
        let plain = file("c.rs", None, 'M');
        let same = file("b.rs", None, 'M');
        assert_eq!(paths_of(&[&renamed, &plain, &same]), ["b.rs", "a.rs", "c.rs"]);
        assert!(paths_of(&[]).is_empty());
    }

    #[test]
    fn the_question_says_what_is_lost() {
        let new = file("n.rs", None, 'A');
        let edited = file("e.rs", None, 'M');
        let renamed = file("r.rs", Some("o.rs"), 'R');
        assert_eq!(
            discard_detail(&[&edited]),
            "The changes to 1 file will be lost. This cannot be undone."
        );
        assert_eq!(
            discard_detail(&[&new]),
            "1 new file will be deleted from the disk. This cannot be undone."
        );
        assert_eq!(
            discard_detail(&[&new, &edited, &renamed]),
            "The changes to 2 files will be lost. 1 new file will be deleted from the disk. This cannot be undone."
        );
    }
}
