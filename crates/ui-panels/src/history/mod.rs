//! The Changes page: one Timeline, newest first, of what changed in the project, with the picked file's diff beside
//! it, or the folder's Files. It holds the working tree (what is not committed yet, with stage, unstage, discard and
//! commit), the agent's edit history (each message's changes, and changes made outside) and the repository's commits,
//! the last two put among each other by time.

mod commit_dialog;
mod commits;
mod detail;
mod groups;
mod worktree;

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::DiffState;
use gpui_kit::component::{Icon, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Task, Window, div, px,
};
use vivianne_runtime::edits::{Changed, Kind, Moment, Recording, Source};
use vivianne_runtime::ledger::now_ms;
use vivianne_ui_base::focus::Reachable as _;

use super::browser::FilesView;
use super::muted;
use self::commits::{Entry, GitState, interleave};
use crate::theme::{self, color};

const LIST_WIDTH: f32 = 340.0;
/// How often the history is read again while the page is open.
const POLL: Duration = Duration::from_secs(2);
/// The most moments listed, newest first.
const SHOWN: usize = 200;

/// What the page asks the app to do.
#[derive(Debug, Clone)]
pub enum ChangesEvent {
    /// Go to the chat with this id.
    OpenChat(String),
    /// Go to Reviews with this pull request picked.
    OpenPullRequest(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Timeline,
    Files,
}

/// Which file of which moment is picked.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Picked {
    moment: u64,
    thread: Option<String>,
    file: Changed,
}

/// The file whose diff is shown, and where on the Timeline it was picked.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Selection {
    Moment(Picked),
    /// A file of a commit (a merge: against its first parent).
    Commit { hash: String, path: String },
    /// A file of the working tree.
    Work { path: String },
}

impl Selection {
    fn path(&self) -> &str {
        match self {
            Self::Moment(picked) => &picked.file.path,
            Self::Commit { path, .. } | Self::Work { path } => path,
        }
    }
}

pub struct ChangesPage {
    /// The project folder, as git is asked about it.
    root: String,
    recording: Recording,
    files: Entity<FilesView>,
    mode: Mode,
    moments: Vec<Moment>,
    /// How far the history was read, once it has been.
    upto: Option<u64>,
    /// Why it cannot be read.
    unreadable: Option<String>,
    open: HashSet<u64>,
    selected: Option<Selection>,
    diff: Option<Entity<DiffState>>,
    /// Said in place of a diff that cannot be drawn.
    note: Option<String>,
    git: GitState,
    /// Reads the history on a timer while the page is on screen; dropping it stops.
    poll: Option<Task<()>>,
}

impl EventEmitter<ChangesEvent> for ChangesPage {}

/// `90_000` ago as `1m ago`; a month or more back, or a clock ahead, as a date.
fn ago(at_ms: u64, now_ms: u64) -> String {
    let secs = |ms: u64| i64::try_from(ms / 1000).unwrap_or(i64::MAX);
    vivianne_tools::git::time::ago_secs(secs(at_ms), secs(now_ms))
}

/// What a moment is called: the message that caused it, or why there is none.
fn title(moment: &Moment) -> String {
    match (&moment.origin.prompt, moment.source) {
        (Some(prompt), _) => prompt.clone(),
        (None, Source::Unclear) => "Unclear which chat".to_owned(),
        (None, Source::Outside) => "Outside".to_owned(),
        (None, Source::Tool | Source::Run) => "A chat's message".to_owned(),
    }
}

impl ChangesPage {
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let files = cx.new(|_| FilesView::new(root.clone()));
        Self {
            root: root.display().to_string(),
            recording: Recording::for_folder(&root),
            files,
            mode: Mode::Timeline,
            moments: Vec::new(),
            upto: None,
            unreadable: None,
            open: HashSet::new(),
            selected: None,
            diff: None,
            note: None,
            git: GitState::default(),
            poll: None,
        }
    }

    pub fn show(&mut self, showing: bool, cx: &mut Context<Self>) {
        if self.poll.is_some() == showing {
            return;
        }
        if !showing {
            self.poll = None;
            return;
        }
        self.read(cx);
        self.files.update(cx, FilesView::refresh);
        self.poll = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(POLL).await;
                if !vivianne_ui_base::perf::window_active() {
                    continue;
                }
                if this.update(cx, Self::read).is_err() {
                    return;
                }
            }
        }));
    }

    /// Reads the history off the UI thread (R2.1), and redraws only when it changed.
    fn read(&mut self, cx: &mut Context<Self>) {
        self.read_git(cx);
        let (recording, upto) = (self.recording.clone(), self.upto);
        let view = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move {
                tokio::task::spawn_blocking(move || recording.moments_since(upto, SHOWN))
                    .await
                    .unwrap_or_else(|error| Err(error.to_string()))
            },
            move |found, cx| {
                view.update(cx, |page, cx| match found {
                    Ok(None) => {}
                    Ok(Some(timeline)) => {
                        // The first moment is opened, so the page does not start closed.
                        if page.upto.is_none()
                            && let Some(newest) = timeline.moments.first()
                        {
                            page.open.insert(newest.id);
                        }
                        page.upto = Some(timeline.upto);
                        page.unreadable = None;
                        page.moments = timeline.moments;
                        page.follow_picked(cx);
                        cx.notify();
                    }
                    Err(error) => {
                        if page.unreadable.as_ref() != Some(&error) {
                            page.unreadable = Some(error);
                            cx.notify();
                        }
                    }
                })
                .ok();
            },
        );
    }

    /// The picked file's moment may have been added to: its diff is then read again.
    fn follow_picked(&mut self, cx: &mut Context<Self>) {
        let Some(Selection::Moment(picked)) = &self.selected else {
            return;
        };
        let now = self
            .moments
            .iter()
            .find(|moment| moment.id == picked.moment)
            .and_then(|moment| moment.files.iter().find(|f| f.path == picked.file.path));
        if let Some(now) = now.filter(|now| **now != picked.file).cloned() {
            let (moment, thread) = (picked.moment, picked.thread.clone());
            self.pick(
                Picked {
                    moment,
                    thread,
                    file: now,
                },
                cx,
            );
        }
    }

    fn switch(&self, cx: &mut Context<Self>) -> Div {
        let tab = |id: &'static str, said: &'static str, mode: Mode, cx: &mut Context<Self>| {
            Button::new(id)
                .ghost()
                .xsmall()
                .label(said)
                .selected(self.mode == mode)
                .on_click(cx.listener(move |page, _, _, cx| {
                    page.mode = mode;
                    cx.notify();
                }))
        };
        div()
            .flex()
            .flex_none()
            .gap(px(2.0))
            .px(px(12.0))
            .py(px(6.0))
            .border_t_1()
            .border_color(color(theme::palette().hairline))
            .child(tab("changes-timeline", "Timeline", Mode::Timeline, cx))
            .child(tab("changes-files", "Files", Mode::Files, cx))
    }

    /// One moment: its head, and its files when it is open.
    fn moment_row(&self, index: usize, moment: &Moment, now: u64, cx: &mut Context<Self>) -> Div {
        let p = theme::palette();
        {
            let this = moment.id;
            let thread = moment.origin.thread.clone();
            let open = self.open.contains(&this);
            let count = moment.files.len();
            let said = format!(
                "{} \u{b7} {count} {}",
                ago(moment.at_ms, now),
                if count == 1 { "file" } else { "files" }
            );
            let head = div()
                .id(("moment", index))
                .flex()
                .items_start()
                .gap(px(6.0))
                .px(px(8.0))
                .py(px(7.0))
                .rounded(px(theme::RADIUS_CONTROL))
                .cursor_pointer()
                .hover(|style| style.bg(color(theme::palette().surface_2)))
                .active(crate::theme::pressed)
                .reachable_list()
                .on_click(cx.listener(move |page, _, _, cx| {
                    if !page.open.remove(&this) {
                        page.open.insert(this);
                    }
                    cx.notify();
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
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color(if moment.origin.thread.is_some() {
                                    p.ink
                                } else {
                                    p.ink_muted
                                }))
                                .child(title(moment)),
                        )
                        .child(
                            div()
                                .text_size(theme::rem(theme::TEXT_XS))
                                .text_color(color(p.ink_subtle))
                                .child(said),
                        ),
                );
            let files = open.then(|| {
                moment.files.iter().enumerate().map(|(at, file)| {
                    let selected = matches!(
                        &self.selected,
                        Some(Selection::Moment(picked))
                            if picked.moment == this && picked.file.path == file.path
                    );
                    let mark = match file.kind() {
                        Kind::Added => ("A", p.success),
                        Kind::Deleted => ("D", p.danger),
                        Kind::Modified => ("M", p.accent_text),
                    };
                    // Within a message, a file no tool was seen to change may be anyone's work.
                    let found = thread.is_some() && file.source == Source::Run;
                    let picked = Picked {
                        moment: this,
                        thread: thread.clone(),
                        file: file.clone(),
                    };
                    div()
                        .id(SharedString::from(format!("moment-{index}-{at}")))
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .pl(px(27.0))
                        .pr(px(8.0))
                        .py(px(3.0))
                        .rounded(px(theme::RADIUS_CONTROL))
                        .cursor_pointer()
                        .when(selected, |row| row.bg(color(theme::palette().surface_2)))
                        .hover(|style| style.bg(color(theme::palette().surface_2)))
                        .active(crate::theme::pressed)
                        .reachable_list()
                        .child(div().text_color(color(mark.1)).child(mark.0))
                        .child(div().flex_1().min_w_0().truncate().child(file.path.clone()))
                        .when(found, |row| {
                            row.child(
                                div()
                                    .flex_none()
                                    .text_size(theme::rem(theme::TEXT_XS))
                                    .text_color(color(theme::palette().ink_subtle))
                                    .child("found"),
                            )
                        })
                        .on_click(cx.listener(move |page, _, _, cx| {
                            page.pick(picked.clone(), cx);
                        }))
                })
            });
            div()
                .flex()
                .flex_col()
                .child(head)
                .children(files.into_iter().flatten())
        }
    }

    /// The Timeline: the working tree, then the moments and the commits, newest first.
    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette();
        let now = now_ms();
        let moments: Vec<u64> = self.moments.iter().map(|m| m.at_ms).collect();
        // The commits that sit inside a pull request's group are not also listed loose.
        let plan = groups::plan(&self.git.commits, &self.git.branches);
        let loose: Vec<usize> = (0..self.git.commits.len())
            .filter(|i| !plan.inside.contains(i))
            .collect();
        let commits: Vec<Option<i64>> = loose
            .iter()
            .map(|&i| vivianne_tools::git::time::epoch(&self.git.commits[i].date))
            .collect();
        let rows: Vec<AnyElement> = interleave(&moments, &commits)
            .into_iter()
            .map(|entry| match entry {
                Entry::Moment(i) => self
                    .moment_row(i, &self.moments[i], now, cx)
                    .into_any_element(),
                Entry::Commit(i) => self.timeline_commit(loose[i], &plan, now, cx),
            })
            .collect();
        let nothing_in_git = self.git.read
            && self.git.commits.is_empty()
            && self.git.work.is_empty()
            && self.git.error.is_none();
        div()
            .id("timeline")
            .w(px(LIST_WIDTH))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .p(px(6.0))
            .border_r_1()
            .border_color(color(p.hairline))
            .children(self.work_group(cx))
            .children((self.upto.is_some() && self.moments.is_empty()).then(|| {
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .child(muted("Nothing has changed since this history started."))
            }))
            .children(rows)
            .children(nothing_in_git.then(|| {
                div()
                    .px(px(8.0))
                    .py(px(6.0))
                    .child(muted("No commits, or not a git repository."))
            }))
    }
}

impl Render for ChangesPage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.mode {
            Mode::Files => self.files.clone().into_any_element(),
            Mode::Timeline => div()
                .size_full()
                .flex()
                .border_t_1()
                .border_color(color(theme::palette().hairline))
                .text_size(theme::rem(theme::TEXT_SM))
                .child(self.list(cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .child(self.detail(cx)),
                )
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.switch(cx))
            .child(div().flex_1().min_h_0().child(body))
    }
}

#[cfg(test)]
mod tests {
    use super::ago;

    #[test]
    fn a_time_reads_in_its_largest_unit() {
        let now = 10 * 86_400_000;
        assert_eq!(ago(now, now), "just now");
        assert_eq!(ago(now - 90_000, now), "1m ago");
        assert_eq!(ago(now - 3 * 3_600_000, now), "3h ago");
        assert_eq!(ago(now - 2 * 86_400_000, now), "2d ago");
        // A month or more back is a date; so is a clock that is hours ahead.
        assert_eq!(ago(0, 400 * 86_400_000), "Jan 1, 1970");
        assert_eq!(ago(now + 3_600_000, now), "Jan 11, 1970");
    }
}
