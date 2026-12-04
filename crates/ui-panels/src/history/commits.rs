//! The git half of the Timeline: the repository's commits, read with the working tree on the page's poll, put among
//! the agent's moments by time, each with its files when opened and quick actions on hover and on keyboard focus.

use std::collections::{HashMap, HashSet};

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, SharedString, Stateful, div, px,
};
use vivianne_tools::git::commits::{CommitFile, CommitStat};
use vivianne_tools::git::worktree::WorkFile;
use vivianne_tools::git::{self, Commit};
use vivianne_ui_base::counts::added_removed;
use vivianne_ui_base::error::error_text;
use vivianne_ui_base::focus::Reachable as _;
use vivianne_ui_base::motion;
use vivianne_ui_base::text::plural;
use vivianne_ui_base::tip::clipped;

use super::{ChangesPage, Selection, ago};
use crate::muted;
use crate::theme::{self, color};

/// The most commits listed.
pub(super) const SHOWN: u32 = 50;

/// One row of the Timeline, by its place in the moments or the commits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entry {
    Moment(usize),
    Commit(usize),
}

/// Both lists are newest first; this is the one list, newest first. A tie puts the moment first, and a commit whose
/// date cannot be read is taken as the oldest.
pub(super) fn interleave(moments_ms: &[u64], commits_secs: &[Option<i64>]) -> Vec<Entry> {
    let moment = |i: usize| i64::try_from(moments_ms[i] / 1000).unwrap_or(i64::MAX);
    let commit = |i: usize| commits_secs[i].unwrap_or(i64::MIN);
    let (mut m, mut c) = (0, 0);
    let mut all = Vec::with_capacity(moments_ms.len() + commits_secs.len());
    while m < moments_ms.len() || c < commits_secs.len() {
        let take_moment = c >= commits_secs.len() || (m < moments_ms.len() && moment(m) >= commit(c));
        if take_moment {
            all.push(Entry::Moment(m));
            m += 1;
        } else {
            all.push(Entry::Commit(c));
            c += 1;
        }
    }
    all
}

/// Where the repository is on GitHub, once it has been looked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) enum Github {
    #[default]
    Unread,
    /// The remote is not a GitHub one, or there is none.
    No,
    At(String),
}

impl Github {
    fn url(&self) -> Option<&str> {
        match self {
            Self::At(url) => Some(url),
            _ => None,
        }
    }
}

/// What the page knows of the repository.
#[derive(Default)]
pub(super) struct GitState {
    /// The first read has come back.
    pub read: bool,
    /// A read is under way: the next tick does not start another.
    pub reading: bool,
    pub commits: Vec<Commit>,
    /// Totals by hash; a commit never changes, so each is read once.
    pub stats: HashMap<String, CommitStat>,
    /// The commits of each pull request's merge, by the merge's hash; a merge's branch never changes, so each is
    /// read once.
    pub branches: HashMap<String, Vec<String>>,
    /// Pull request groups opened or closed by hand, by the merge's hash; the others follow `groups::open_by_default`.
    pub groups_open: HashMap<String, bool>,
    pub work: Vec<WorkFile>,
    /// Why the working tree could not be read.
    pub error: Option<String>,
    /// The GitHub address of the repository, once looked for.
    pub github: Github,
    pub open: HashSet<String>,
    /// The files of each opened commit, or why they could not be read.
    pub files: HashMap<String, Result<Vec<CommitFile>, String>>,
    /// A move on files that is running.
    pub busy: Option<&'static str>,
    /// Why the last move failed.
    pub note: Option<String>,
}

/// What one read of the repository found.
pub(super) struct Loaded {
    commits: Vec<Commit>,
    stats: HashMap<String, CommitStat>,
    branches: HashMap<String, Vec<String>>,
    work: Result<Vec<WorkFile>, String>,
    github: Github,
}

/// Reads the commits (with the totals not known yet) and the working tree. Not-yet-known remote is looked for once.
async fn load(
    root: String,
    mut stats: HashMap<String, CommitStat>,
    mut branches: HashMap<String, Vec<String>>,
    github: Github,
) -> Loaded {
    let commits = git::log(&root, SHOWN).await;
    stats.retain(|hash, _| commits.iter().any(|c| c.hash == *hash));
    if commits.iter().any(|c| !stats.contains_key(&c.hash)) {
        stats.extend(git::commits::log_stats(&root, SHOWN).await);
    }
    branches.retain(|hash, _| commits.iter().any(|c| c.hash == *hash));
    for merge in commits
        .iter()
        .filter(|c| c.merge && git::commits::pr_number(&c.message).is_some())
    {
        if !branches.contains_key(&merge.hash) {
            let found = git::commits::merge_branch_commits(&root, &merge.hash).await;
            branches.insert(merge.hash.clone(), found);
        }
    }
    let github = match github {
        Github::Unread => git::remote(&root)
            .await
            .and_then(|r| r.github_url())
            .map_or(Github::No, Github::At),
        known => known,
    };
    Loaded {
        commits,
        stats,
        branches,
        work: git::worktree::work_files(&root).await,
        github,
    }
}

/// A row's quick actions: out of sight until the row is hovered or one of them has keyboard focus, and drawn over
/// the row's end so they take no room from the text.
pub(super) fn quick_actions(id: impl Into<SharedString>, group: SharedString) -> Stateful<Div> {
    div()
        .id(id.into())
        .focusable()
        .absolute()
        .top(px(4.0))
        .right(px(4.0))
        .flex()
        .items_center()
        .gap(px(2.0))
        .p(px(1.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .bg(color(theme::palette().surface_2))
        .opacity(0.0)
        .group_hover(group, |style| style.opacity(1.0))
        .in_focus(|style| style.opacity(1.0))
}

/// `A`, `D`, `M`, `R` or `U` with the colour it has; the letter says it without the colour.
pub(super) fn mark(status: char) -> (String, u32) {
    let p = theme::palette();
    let hex = match status {
        'A' => p.success,
        'D' => p.danger,
        'U' => p.warning,
        _ => p.accent_text,
    };
    (status.to_string(), hex)
}

/// `+3 −1`, or `binary` for a file without counts.
pub(super) fn counts(added: Option<u32>, removed: Option<u32>) -> Div {
    let p = theme::palette();
    let row = div()
        .flex_none()
        .flex()
        .gap(px(6.0))
        .font_family(theme::MONO)
        .text_size(theme::rem(theme::TEXT_XS));
    match (added, removed) {
        (Some(a), Some(d)) => row.child(added_removed(a, d)),
        _ => row
            .text_color(color(p.ink_muted))
            .child("binary".to_owned()),
    }
}

/// A word in a frame ("Merge", "PR #12"), so what a commit is is not told by colour.
fn badge(text: String) -> Div {
    let p = theme::palette();
    div()
        .flex_none()
        .px(px(4.0))
        .rounded(px(4.0))
        .border_1()
        .border_color(color(p.hairline_strong))
        .text_size(theme::rem(theme::TEXT_XS))
        .text_color(color(p.ink_muted))
        .child(text)
}

/// The quick action that goes to a pull request on the Reviews page.
pub(super) fn pr_button(id: impl Into<gpui_kit::ElementId>, number: u64, cx: &mut Context<ChangesPage>) -> Button {
    Button::new(id)
        .ghost()
        .xsmall()
        .icon(Icon::empty().path("icons/git-pull-request.svg"))
        .tooltip(format!("Open pull request #{number}"))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.emit(super::ChangesEvent::OpenPullRequest(number));
        }))
}

impl ChangesPage {
    /// Reads the repository off the UI thread (R2.1), once at a time, and redraws only when it changed.
    pub(super) fn read_git(&mut self, cx: &mut Context<Self>) {
        if self.git.reading {
            return;
        }
        self.git.reading = true;
        let (root, stats, branches, github) = (
            self.root.clone(),
            self.git.stats.clone(),
            self.git.branches.clone(),
            self.git.github.clone(),
        );
        let view = cx.entity().downgrade();
        crate::backend::run(cx, load(root, stats, branches, github), move |loaded, cx| {
            view.update(cx, |page, cx| page.apply_git(loaded, cx)).ok();
        });
    }

    fn apply_git(&mut self, loaded: Loaded, cx: &mut Context<Self>) {
        let git = &mut self.git;
        git.reading = false;
        let (work, error) = match loaded.work {
            Ok(work) => (work, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        let changed = !git.read
            || git.commits != loaded.commits
            || git.stats != loaded.stats
            || git.branches != loaded.branches
            || git.work != work
            || git.error != error;
        git.github = loaded.github;
        if !changed {
            return;
        }
        let before = std::mem::replace(&mut git.work, work);
        (git.read, git.commits, git.stats, git.branches, git.error) =
            (true, loaded.commits, loaded.stats, loaded.branches, error);
        self.follow_work(&before, cx);
        cx.notify();
    }

    /// Opens or closes a commit's files, reading them the first time.
    fn toggle_commit(&mut self, hash: &str, cx: &mut Context<Self>) {
        if !self.git.open.remove(hash) {
            self.git.open.insert(hash.to_owned());
            if !self.git.files.contains_key(hash) {
                let (root, hash, view) = (self.root.clone(), hash.to_owned(), cx.entity().downgrade());
                crate::backend::run(
                    cx,
                    {
                        let hash = hash.clone();
                        async move { git::commits::commit_files(&root, &hash).await }
                    },
                    move |files, cx| {
                        view.update(cx, |page, cx| {
                            page.git.files.insert(hash, files);
                            cx.notify();
                        })
                        .ok();
                    },
                );
            }
        }
        cx.notify();
    }

    /// One commit: its head, its quick actions, and its files when it is open.
    pub(super) fn commit_row(&self, index: usize, now: u64, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::palette();
        let commit = &self.git.commits[index];
        let open = self.git.open.contains(&commit.hash);
        let group = SharedString::from(format!("commit-group-{index}"));
        let when = git::time::epoch(&commit.date)
            .and_then(|secs| u64::try_from(secs).ok())
            .map_or_else(String::new, |secs| ago(secs * 1000, now));
        let stat = self.git.stats.get(&commit.hash);
        let files = stat.map_or_else(String::new, |s| {
            format!(" \u{b7} {}", plural(u64::from(s.files), "file", "files"))
        });
        let hash = commit.hash.clone();
        let pr = git::commits::pr_number(&commit.message);
        let head = div()
            .id(("commit", index))
            .flex_1()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(6.0))
            .px(px(8.0))
            .py(px(7.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .cursor_pointer()
            .active(crate::theme::pressed)
            .reachable_list()
            .on_click(cx.listener({
                let hash = hash.clone();
                move |page, _, _, cx| page.toggle_commit(&hash, cx)
            }))
            .child(
                Icon::new(if open {
                    IconName::ChevronDown
                } else {
                    IconName::ChevronRight
                })
                .size(px(13.0))
                .text_color(color(p.ink_subtle)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex_none()
                                    .font_family(theme::MONO)
                                    .text_size(theme::rem(theme::TEXT_XS))
                                    .text_color(color(p.ink_muted))
                                    .child(commit.hash.chars().take(7).collect::<String>()),
                            )
                            .child(
                                clipped(format!("commit-subject-{index}"), commit.message.clone())
                                    .flex_1()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(color(p.ink)),
                            )
                            .children(commit.merge.then(|| badge("Merge".to_owned())))
                            .children(
                                pr.filter(|_| !commit.merge)
                                    .map(|number| badge(format!("PR #{number}"))),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .text_size(theme::rem(theme::TEXT_XS))
                            .text_color(color(p.ink_subtle))
                            .child(clipped(
                                format!("commit-meta-{index}"),
                                format!("{} \u{b7} {when}{files}", commit.author),
                            ))
                            .children(stat.map(|s| added_removed(s.added, s.removed))),
                    ),
            );
        let copy = hash.clone();
        let actions = quick_actions(format!("commit-actions-{index}"), group.clone())
            .child(
                Button::new(("commit-copy", index))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Copy)
                    .tooltip("Copy hash")
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                    }),
            )
            .children(pr.map(|number| pr_button(("commit-pr", index), number, cx)))
            .children(self.git.github.url().map(|repo| {
                let url = format!("{repo}/commit/{hash}");
                Button::new(("commit-github", index))
                    .ghost()
                    .xsmall()
                    .icon(IconName::Github)
                    .tooltip("Open on GitHub")
                    .on_click(move |_, _, cx| cx.open_url(&url))
            }));
        let top = div()
            .id(("commit-row", index))
            .relative()
            .group(group)
            .rounded(px(theme::RADIUS_CONTROL))
            .hover(|style| style.bg(color(theme::palette().surface_2)))
            .child(div().flex().child(head))
            .child(actions);
        div()
            .flex()
            .flex_col()
            .child(top)
            .children(open.then(|| self.commit_files(index, cx)))
            .into_any_element()
    }

    /// An opened commit's files, or that they are being read, or why they could not be.
    fn commit_files(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::palette();
        let hash = self.git.commits[index].hash.clone();
        let pad = |row: Div| row.pl(px(27.0)).pr(px(8.0)).py(px(3.0));
        match self.git.files.get(&hash) {
            None => pad(div()).child(motion::busy("Reading\u{2026}")).into_any_element(),
            Some(Err(error)) => pad(div()).child(error_text(error.clone())).into_any_element(),
            Some(Ok(files)) if files.is_empty() => {
                pad(div()).child(muted("No file changes.")).into_any_element()
            }
            Some(Ok(files)) => div()
                .flex()
                .flex_col()
                .children(files.iter().enumerate().map(|(at, file)| {
                    let selection = Selection::Commit {
                        hash: hash.clone(),
                        path: file.path.clone(),
                    };
                    let selected = self.selected.as_ref() == Some(&selection);
                    let (letter, hex) = mark(file.status);
                    let name = file.old_path.as_ref().map_or_else(
                        || file.path.clone(),
                        |old| format!("{old} \u{2192} {}", file.path),
                    );
                    pad(div())
                        .id(SharedString::from(format!("commit-{index}-{at}")))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .rounded(px(theme::RADIUS_CONTROL))
                        .cursor_pointer()
                        .when(selected, |row| row.bg(color(p.surface_2)))
                        .hover(|style| style.bg(color(theme::palette().surface_2)))
                        .active(crate::theme::pressed)
                        .reachable_list()
                        .child(div().flex_none().text_color(color(hex)).child(letter))
                        .child(
                            clipped(format!("commit-file-{index}-{at}"), name).flex_1(),
                        )
                        .child(counts(file.added, file.removed))
                        .on_click(cx.listener(move |page, _, _, cx| {
                            page.select(selection.clone(), cx);
                        }))
                }))
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Entry, interleave};

    #[test]
    fn moments_and_commits_are_one_list_newest_first() {
        let moments = [9_000_000, 5_000_000, 1_000_000];
        let commits = [Some(8000), Some(5000), Some(500)];
        assert_eq!(
            interleave(&moments, &commits),
            [
                Entry::Moment(0),
                Entry::Commit(0),
                // The same second: the moment first.
                Entry::Moment(1),
                Entry::Commit(1),
                Entry::Moment(2),
                Entry::Commit(2),
            ]
        );
    }

    #[test]
    fn one_list_alone_and_unreadable_dates_keep_their_order() {
        assert!(interleave(&[], &[]).is_empty());
        assert_eq!(
            interleave(&[3000, 2000], &[]),
            [Entry::Moment(0), Entry::Moment(1)]
        );
        assert_eq!(
            interleave(&[], &[Some(5), None, Some(1)]),
            [Entry::Commit(0), Entry::Commit(1), Entry::Commit(2)]
        );
        // A commit with no readable date sorts below every moment.
        assert_eq!(
            interleave(&[1000], &[None]),
            [Entry::Moment(0), Entry::Commit(0)]
        );
    }
}
