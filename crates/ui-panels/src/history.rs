//! The Changes page: a Timeline of the project's edit history (each message's changes, and changes made outside) with
//! the picked file's diff, or the folder's Files.

use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::diff::{Diff, DiffState};
use gpui_kit::component::{Icon, IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, Context, Div, Entity, EventEmitter, FontWeight, SharedString, Task, Window, div, px,
};
use vivianne_runtime::edits::{Changed, Kind, Moment, NoDiff, Recording, Source};
use vivianne_runtime::ledger::now_ms;
use vivianne_ui_base::focus::Reachable as _;

use super::browser::FilesView;
use super::muted;
use crate::diff_view::diff_view;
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

pub struct ChangesPage {
    recording: Recording,
    files: Entity<FilesView>,
    mode: Mode,
    moments: Vec<Moment>,
    /// How far the history was read, once it has been.
    upto: Option<u64>,
    /// Why it cannot be read.
    unreadable: Option<String>,
    open: HashSet<u64>,
    picked: Option<Picked>,
    diff: Option<Entity<DiffState>>,
    /// Said in place of a diff that cannot be drawn.
    note: Option<&'static str>,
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

fn why(no: NoDiff) -> &'static str {
    match no {
        NoDiff::NotKept => "This file is binary or too large to keep.",
        NoDiff::Gone => "This content is no longer kept.",
        NoDiff::NoHistory => "The change could not be read.",
    }
}

impl ChangesPage {
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let files = cx.new(|_| FilesView::new(root.clone()));
        Self {
            recording: Recording::for_folder(&root),
            files,
            mode: Mode::Timeline,
            moments: Vec::new(),
            upto: None,
            unreadable: None,
            open: HashSet::new(),
            picked: None,
            diff: None,
            note: None,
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
        let Some(picked) = &self.picked else {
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

    fn pick(&mut self, picked: Picked, cx: &mut Context<Self>) {
        self.picked = Some(picked.clone());
        self.diff = None;
        self.note = None;
        let (recording, file) = (self.recording.clone(), picked.file.clone());
        let view = cx.entity().downgrade();
        crate::backend::run(
            cx,
            async move {
                tokio::task::spawn_blocking(move || recording.diff(&file).map_err(why))
                    .await
                    .unwrap_or_else(|_| Err(why(NoDiff::NoHistory)))
            },
            move |made: Result<String, &'static str>, cx| {
                view.update(cx, |page, cx| {
                    // Another file may have been picked meanwhile.
                    if page.picked.as_ref() != Some(&picked) {
                        return;
                    }
                    match made {
                        Ok(patch) => {
                            page.diff = diff_view(&patch, cx);
                            if page.diff.is_none() {
                                page.note = Some("Only line endings or an empty file changed.");
                            }
                        }
                        Err(why) => page.note = Some(why),
                    }
                    cx.notify();
                })
                .ok();
            },
        );
        cx.notify();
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

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette();
        let now = now_ms();
        let rows = self.moments.iter().enumerate().map(|(index, moment)| {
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
                                .text_size(px(theme::TEXT_XS))
                                .text_color(color(p.ink_subtle))
                                .child(said),
                        ),
                );
            let files = open.then(|| {
                moment.files.iter().enumerate().map(|(at, file)| {
                    let selected = self.picked.as_ref().is_some_and(|picked| {
                        picked.moment == this && picked.file.path == file.path
                    });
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
                                    .text_size(px(theme::TEXT_XS))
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
        });
        div()
            .id("timeline")
            .w(px(LIST_WIDTH))
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .p(px(6.0))
            .border_r_1()
            .border_color(color(p.hairline))
            .children(rows)
    }

    fn detail(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = theme::palette();
        let quiet = |said: &str| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(muted(said.to_owned()))
                .into_any_element()
        };
        if let Some(error) = &self.unreadable {
            return quiet(error);
        }
        if self.upto.is_some() && self.moments.is_empty() {
            return quiet("Nothing has changed since this history started.");
        }
        let Some(picked) = &self.picked else {
            return quiet("Pick a file to see what changed.");
        };
        let thread = picked.thread.clone();
        let head = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(14.0))
            .py(px(7.0))
            .border_b_1()
            .border_color(color(p.hairline))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(picked.file.path.clone()),
            )
            .children(thread.map(|thread| {
                Button::new("changes-open-chat")
                    .outline()
                    .xsmall()
                    .label("Open chat")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.emit(ChangesEvent::OpenChat(thread.clone()));
                    }))
            }));
        let body = match (&self.diff, self.note) {
            (Some(diff), _) => Diff::new(diff)
                .header_visible(false)
                .size_full()
                .into_any_element(),
            (None, Some(note)) => quiet(note),
            (None, None) => quiet("Reading\u{2026}"),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(head)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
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
                .text_size(px(theme::TEXT_SM))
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
