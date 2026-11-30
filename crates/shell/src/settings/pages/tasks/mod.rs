//! Scheduled tasks on Settings, Automations: filtering and searching them, writing and editing one, its delivery
//! records, run now, pause, delete and clearing the ended. The rules are `vivianne_runtime::schedule::board`.
//!
//! Port of `ui-schedule`.

mod editor;

use std::collections::HashSet;
use std::time::Duration;

use chrono::{DateTime, Local};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Window, div, px};
use vivianne_runtime::schedule::board::{self, State};
use vivianne_runtime::schedule::store::{Entry, MAX_PAGE, Patch, Store, StoreError};

use self::editor::Editor;
use crate::app::requests::{self, Ask};
use crate::settings::widgets::{muted, strong};
use crate::theme::{self, color};

const REFRESH: Duration = Duration::from_secs(2);

pub struct TasksView {
    store: Store,
    entries: Vec<Entry>,
    /// The delivered-to conversations that are still saved, looked up with the tasks.
    kept: HashSet<String>,
    loaded: bool,
    /// `None` lists every state.
    filter: Option<State>,
    search: Entity<InputState>,
    editor: Option<Editor>,
    problem: Option<String>,
}

pub(super) fn now() -> i64 {
    i64::try_from(vivianne_runtime::automation::now_ms()).unwrap_or(i64::MAX)
}

/// An epoch time as the person's own clock reads it.
pub(super) fn when(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms).map_or_else(
        || "unknown".to_owned(),
        |t| {
            t.with_timezone(&Local)
                .format("%a %d %b, %H:%M")
                .to_string()
        },
    )
}

fn read(store: &Store) -> Result<Vec<Entry>, StoreError> {
    let mut all = Vec::new();
    loop {
        let (page, total) = store.list(None, all.len(), MAX_PAGE)?;
        let more = !page.is_empty();
        all.extend(page);
        if !more || all.len() >= total {
            return Ok(all);
        }
    }
}

impl TasksView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::on(Store::standard(), window, cx)
    }

    fn on(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Search title, instructions or conversation")
        });
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                if this.update(cx, TasksView::load).is_err() {
                    return;
                }
            }
        })
        .detach();
        let mut view = Self {
            store,
            entries: Vec::new(),
            kept: HashSet::new(),
            loaded: false,
            filter: Some(State::Enabled),
            search,
            editor: None,
            problem: None,
        };
        view.load(cx);
        view
    }

    /// Reads off the UI thread.
    pub(super) fn load(&mut self, cx: &mut Context<Self>) {
        let store = self.store.clone();
        let found = cx.background_executor().spawn(async move {
            let entries = read(&store)?;
            let kept: HashSet<String> = entries
                .iter()
                .flat_map(|e| &e.deliveries)
                .map(|d| d.session_id.clone())
                .filter(|id| vivianne_runtime::store::exists(id))
                .collect();
            Ok::<_, StoreError>((entries, kept))
        });
        cx.spawn(async move |this, cx| {
            let found = found.await;
            this.update(cx, |view, cx| match found {
                Ok((entries, kept)) => {
                    view.loaded = true;
                    if view.entries != entries || view.kept != kept {
                        view.kept = kept;
                        view.entries = entries;
                        cx.notify();
                    }
                }
                Err(why) => {
                    view.problem = Some(why.to_string());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Runs a change to the store off the UI thread, says what went wrong, and reads again.
    pub(super) fn change<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(Store) -> Result<T, StoreError> + Send + 'static,
        done: impl FnOnce(&mut Self, Result<T, StoreError>, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let store = self.store.clone();
        let finished = cx.background_executor().spawn(async move { work(store) });
        cx.spawn(async move |this, cx| {
            let result = finished.await;
            this.update(cx, |view, cx| {
                view.problem = result.as_ref().err().map(ToString::to_string);
                done(view, result, cx);
                view.load(cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn set_active(&mut self, entry: &Entry, active: bool, cx: &mut Context<Self>) {
        let (id, expected) = (entry.task.id.clone(), entry.task.updated_at);
        let patch = Patch {
            active: Some(active),
            ..Patch::default()
        };
        self.change(
            move |store| store.edit(&id, &patch, Some(expected), now()),
            |view, result, _| {
                // The open form follows the task it is editing.
                if let (Ok(entry), Some(editor)) = (result, view.editor.as_mut()) {
                    editor.follow(entry);
                }
            },
            cx,
        );
    }

    fn delete(id: String, window: &mut Window, cx: &mut Context<Self>) {
        crate::chat::confirm(
            window,
            cx,
            "Delete this task?",
            "The task and its delivery records go. Conversations and messages already delivered stay.",
            "Delete",
            move |view, cx| {
                board::dequeue(&id);
                view.change(
                    {
                        let id = id.clone();
                        move |store| store.delete(&id, None)
                    },
                    |view, result, _| {
                        if result.is_ok() {
                            view.editor = None;
                        }
                    },
                    cx,
                );
            },
        );
    }

    fn clear_ended(window: &mut Window, cx: &mut Context<Self>) {
        crate::chat::confirm(
            window,
            cx,
            "Clear all ended tasks?",
            "Their delivery records go too. Enabled and paused tasks stay.",
            "Clear ended",
            |view, cx| view.change(|store| board::clear_ended(&store, now()), |_, _, _| {}, cx),
        );
    }

    fn open(&mut self, entry: Option<Entry>, window: &mut Window, cx: &mut Context<Self>) {
        self.problem = None;
        self.editor = Some(Editor::new(entry, window, cx));
        cx.notify();
    }

    fn toolbar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = State::ALL.into_iter().map(Some).chain([None]);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.0))
                    .children(choices.enumerate().map(|(index, choice)| {
                        Button::new(("task-filter", index))
                            .ghost()
                            .small()
                            .label(choice.map_or("All", State::label))
                            .selected(self.filter == choice)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.filter = choice;
                                cx.notify();
                            }))
                    }))
                    .child(div().flex_1())
                    .child(
                        Button::new("task-clear")
                            .ghost()
                            .small()
                            .label("Clear ended…")
                            .disabled(
                                !self
                                    .entries
                                    .iter()
                                    .any(|e| board::state(e, now()) == State::Ended),
                            )
                            .on_click(
                                cx.listener(|_, _, window, cx| Self::clear_ended(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("task-in-chat")
                            .outline()
                            .small()
                            .label("Create in a conversation")
                            .on_click(|_, window, cx| {
                                requests::ask(Ask::CreateTaskInChat);
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        Button::new("task-new")
                            .primary()
                            .small()
                            .label("New task")
                            .on_click(
                                cx.listener(|view, _, window, cx| view.open(None, window, cx)),
                            ),
                    ),
            )
            .child(Input::new(&self.search).small().cleanable(true))
    }

    fn row(&self, entry: &Entry, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = board::state(entry, now());
        let open = entry.clone();
        let selected = self
            .editor
            .as_ref()
            .is_some_and(|e| e.id() == Some(entry.task.id.as_str()));
        let next = if board::is_queued(&entry.task.id) {
            "queued to run".to_owned()
        } else if state == State::Enabled {
            format!("next {}", when(entry.task.scheduled_at))
        } else {
            state.label().to_lowercase()
        };
        div()
            .id(SharedString::from(format!("task-{}", entry.task.id)))
            .flex()
            .justify_between()
            .gap(px(10.0))
            .px(px(8.0))
            .py(px(6.0))
            .rounded(px(8.0))
            .when(selected, |row| row.bg(color(theme::palette().surface_2)))
            .child(
                div()
                    .min_w_0()
                    .child(strong(entry.task.title.clone()))
                    .child(
                        div()
                            .truncate()
                            .text_color(color(theme::palette().ink_muted))
                            .child(entry.task.prompt.clone()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(color(theme::palette().ink_muted))
                    .child(next),
            )
            .on_click(
                cx.listener(move |view, _, window, cx| view.open(Some(open.clone()), window, cx)),
            )
    }
}

impl Render for TasksView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value();
        let listed: Vec<Entry> = self
            .entries
            .iter()
            .filter(|e| board::shown(e, self.filter, &query, now()))
            .cloned()
            .collect();
        let empty = if !self.loaded {
            Some("Loading…")
        } else if self.entries.is_empty() {
            Some(
                "No scheduled tasks. Make one here, or ask the agent: \"remind me here tomorrow at 9\".",
            )
        } else if listed.is_empty() {
            Some("No tasks match.")
        } else {
            None
        };
        let rows: Vec<_> = listed
            .iter()
            .map(|e| self.row(e, cx).into_any_element())
            .collect();
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(self.toolbar(cx))
            .children(
                self.problem
                    .clone()
                    .map(|why| div().text_color(color(theme::palette().danger)).child(why)),
            )
            .children(empty.map(muted))
            .children(rows)
            .children(self.editor_panel(cx))
    }
}

/// Opens a conversation from a delivery record, leaving Settings.
pub(super) fn open_conversation(id: String, window: &mut Window, cx: &mut gpui_kit::App) {
    requests::ask(Ask::OpenThread(id));
    window.close_dialog(cx);
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
