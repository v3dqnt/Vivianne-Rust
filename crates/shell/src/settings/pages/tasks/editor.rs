//! One task's form (rules) and its delivery records.

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState, Textarea, TextareaState};
use gpui_kit::component::{Disableable as _, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Entity, Window, div, px};
use vivianne_runtime::schedule::board::{self, Destination, Draft, Repeat};
use vivianne_runtime::schedule::store::{Entry, StoreError};

use super::{TasksView, now, open_conversation, when};
use crate::settings::widgets::{muted, strong};
use crate::theme::{self, color};

pub struct Editor {
    /// The task as the form was filled from; `None` for a new one.
    original: Option<Entry>,
    title: Entity<InputState>,
    prompt: Entity<TextareaState>,
    date: Entity<InputState>,
    time: Entity<InputState>,
    every: Entity<InputState>,
    month_day: Entity<InputState>,
    cron: Entity<InputState>,
    zone: Entity<InputState>,
    /// The zone the form was filled in.
    filled_in: String,
    pub(super) repeat: Repeat,
    weekdays: std::collections::BTreeSet<u8>,
    destination: Destination,
    records: bool,
    /// The task changed since the form was filled.
    stale: bool,
}

fn line(value: &str, window: &mut Window, cx: &mut Context<TasksView>) -> Entity<InputState> {
    let value = value.to_owned();
    let state = cx.new(|cx| InputState::new(window, cx).default_value(value));
    cx.observe(&state, |_, _, cx| cx.notify()).detach();
    state
}

impl Editor {
    pub fn new(entry: Option<Entry>, window: &mut Window, cx: &mut Context<TasksView>) -> Self {
        let zone = board::local_zone();
        let draft = entry
            .as_ref()
            .map_or_else(|| Draft::new(now(), &zone), |e| Draft::of(&e.task, &zone));
        let text = draft.prompt.clone();
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .default_value(text)
        });
        cx.observe(&prompt, |_, _, cx| cx.notify()).detach();
        Self {
            original: entry,
            title: line(&draft.title, window, cx),
            prompt,
            date: line(&draft.date, window, cx),
            time: line(&draft.time, window, cx),
            every: line(&draft.every, window, cx),
            month_day: line(&draft.month_day, window, cx),
            cron: line(&draft.cron, window, cx),
            zone: line(&draft.zone, window, cx),
            filled_in: zone,
            repeat: draft.repeat,
            weekdays: draft.weekdays,
            destination: draft.destination,
            records: false,
            stale: false,
        }
    }

    pub fn id(&self) -> Option<&str> {
        self.original.as_ref().map(|e| e.task.id.as_str())
    }

    /// Takes a newer copy of the task whose timing and text the person has not touched (pause, resume).
    pub fn follow(&mut self, entry: Entry) {
        if self.id() == Some(entry.task.id.as_str()) {
            self.original = Some(entry);
            self.stale = false;
        }
    }

    pub fn draft(&self, cx: &gpui_kit::App) -> Draft {
        let read = |state: &Entity<InputState>| state.read(cx).value().to_string();
        Draft {
            title: read(&self.title),
            prompt: self.prompt.read(cx).value().to_string(),
            repeat: self.repeat,
            date: read(&self.date),
            time: read(&self.time),
            every: read(&self.every),
            weekdays: self.weekdays.clone(),
            month_day: read(&self.month_day),
            cron: read(&self.cron),
            zone: read(&self.zone),
            destination: self.destination,
        }
    }

    /// Whether there is something to save, or why it cannot be.
    pub fn savable(&self, cx: &gpui_kit::App) -> Result<bool, String> {
        let draft = self.draft(cx);
        match &self.original {
            Some(entry) => Ok(draft.patch(&entry.task, &self.filled_in)?.is_some()),
            None => draft.create("new", now()).map(|_| true),
        }
    }

    /// Anything typed over what is stored, valid or not.
    fn dirty(&self, cx: &gpui_kit::App) -> bool {
        self.original
            .as_ref()
            .is_some_and(|e| self.draft(cx) != Draft::of(&e.task, &self.filled_in))
    }
}

impl TasksView {
    /// Saves the form. A task changed elsewhere keeps the draft and says so.
    pub(super) fn save(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let draft = editor.draft(cx);
        let result = match &editor.original {
            Some(entry) => {
                let (id, expected) = (entry.task.id.clone(), entry.task.updated_at);
                match draft.patch(&entry.task, &editor.filled_in) {
                    Ok(Some(patch)) => Ok((Some((id, expected, patch)), None)),
                    Ok(None) => return,
                    Err(why) => Err(why),
                }
            }
            None => draft
                .create(&uuid::Uuid::new_v4().to_string(), now())
                .map(|task| (None, Some(task))),
        };
        let (patch, task) = match result {
            Ok(ready) => ready,
            Err(why) => {
                self.problem = Some(why);
                cx.notify();
                return;
            }
        };
        self.change(
            move |store| match (patch, task) {
                (Some((id, expected, patch)), _) => store.edit(&id, &patch, Some(expected), now()),
                (None, Some(task)) => store.add(task),
                (None, None) => Err(StoreError::Conflict),
            },
            |view, result, _| match (result, view.editor.as_mut()) {
                (Ok(entry), Some(editor)) => {
                    editor.original = Some(entry);
                    editor.stale = false;
                }
                (Err(StoreError::Conflict), Some(editor)) => editor.stale = true,
                _ => {}
            },
            cx,
        );
    }

    /// After a conflict: the person's changed fields are put over the latest task, to be looked at and saved.
    fn review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let latest = self
            .entries
            .iter()
            .find(|e| Some(e.task.id.as_str()) == editor.id());
        let (Some(latest), Some(old)) = (latest.cloned(), editor.original.clone()) else {
            return;
        };
        let zone = editor.filled_in.clone();
        let merged = editor
            .draft(cx)
            .over(&Draft::of(&old.task, &zone), Draft::of(&latest.task, &zone));
        let mut fresh = Editor::new(Some(latest), window, cx);
        let set = |state: &Entity<InputState>,
                   value: String,
                   window: &mut Window,
                   cx: &mut Context<Self>| {
            state.update(cx, |state, cx| state.set_value(value, window, cx));
        };
        set(&fresh.title, merged.title, window, cx);
        fresh
            .prompt
            .update(cx, |state, cx| state.set_value(merged.prompt, window, cx));
        set(&fresh.date, merged.date, window, cx);
        set(&fresh.time, merged.time, window, cx);
        set(&fresh.every, merged.every, window, cx);
        set(&fresh.month_day, merged.month_day, window, cx);
        set(&fresh.cron, merged.cron, window, cx);
        set(&fresh.zone, merged.zone, window, cx);
        fresh.repeat = merged.repeat;
        fresh.weekdays = merged.weekdays;
        fresh.destination = merged.destination;
        self.editor = Some(fresh);
        self.problem = None;
        cx.notify();
    }

    pub(super) fn editor_panel(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let editor = self.editor.as_ref()?;
        let head = div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .child(strong(if editor.original.is_some() {
                "Edit task"
            } else {
                "New task"
            }))
            .child(div().flex_1())
            .when(editor.original.is_some(), |head| {
                head.children(
                    [(false, "Rules"), (true, "Records")].map(|(records, label)| {
                        Button::new(label)
                            .ghost()
                            .small()
                            .label(label)
                            .selected(editor.records == records)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                if let Some(editor) = view.editor.as_mut() {
                                    editor.records = records;
                                }
                                cx.notify();
                            }))
                    }),
                )
            })
            .child(
                Button::new("task-editor-close")
                    .ghost()
                    .small()
                    .label("Close")
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.editor = None;
                        view.problem = None;
                        cx.notify();
                    })),
            );
        let body = if editor.records {
            self.records(editor)
        } else {
            self.rules(editor, cx)
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .pt(px(10.0))
                .border_t_1()
                .border_color(color(theme::palette().hairline))
                .child(head)
                .child(body)
                .into_any_element(),
        )
    }

    fn records(&self, editor: &Editor) -> AnyElement {
        // The latest copy: a delivery may have happened since the form was filled.
        let entry = self
            .entries
            .iter()
            .find(|e| Some(e.task.id.as_str()) == editor.id())
            .or(editor.original.as_ref());
        let deliveries = entry.map(|e| e.deliveries.clone()).unwrap_or_default();
        if deliveries.is_empty() {
            return muted("Nothing has been delivered yet.").into_any_element();
        }
        let rows = deliveries
            .into_iter()
            .rev()
            .enumerate()
            .map(|(index, delivery)| {
                let session = delivery.session_id.clone();
                let there = self.kept.contains(&session);
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(muted(format!(
                        "due {} · delivered {}",
                        when(delivery.occurrence_at),
                        when(delivery.delivered_at)
                    )))
                    .child(
                        Button::new(("task-record", index))
                            .ghost()
                            .xsmall()
                            .label(if there {
                                "Open conversation"
                            } else {
                                "Conversation gone"
                            })
                            .disabled(!there)
                            .on_click(move |_, window, cx| {
                                open_conversation(session.clone(), window, cx);
                            }),
                    )
            });
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(rows)
            .child(muted(
                "The newest 20 are kept. They record delivery, not how the run went.",
            ))
            .into_any_element()
    }

    fn rules(&self, editor: &Editor, cx: &mut Context<Self>) -> AnyElement {
        let field = |label: &'static str, input: &Entity<InputState>| {
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .w(px(110.0))
                        .flex_none()
                        .text_color(color(theme::palette().ink_muted))
                        .child(label),
                )
                .child(div().flex_1().child(Input::new(input).small()))
        };
        let repeats = Repeat::ALL.into_iter().enumerate().map(|(index, repeat)| {
            Button::new(("task-repeat", index))
                .ghost()
                .xsmall()
                .label(repeat.label())
                .selected(editor.repeat == repeat)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(editor) = view.editor.as_mut() {
                        editor.repeat = repeat;
                    }
                    cx.notify();
                }))
        });
        let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            .into_iter()
            .zip(1u8..)
            .map(|(label, day)| {
                Button::new(label)
                    .ghost()
                    .xsmall()
                    .label(label)
                    .selected(editor.weekdays.contains(&day))
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if let Some(editor) = view.editor.as_mut()
                            && !editor.weekdays.remove(&day)
                        {
                            editor.weekdays.insert(day);
                        }
                        cx.notify();
                    }))
            });
        let linked = editor
            .original
            .as_ref()
            .and_then(|e| board::linked(&e.task.target).map(str::to_owned));
        let destinations = [
            (Destination::Current, "Current conversation"),
            (Destination::OneNew, "One new conversation"),
            (Destination::NewEachTime, "A new one every time"),
        ]
        .into_iter()
        .filter(|(d, _)| *d != Destination::Current || linked.is_some())
        .map(|(destination, label)| {
            Button::new(label)
                .ghost()
                .xsmall()
                .label(label)
                .selected(editor.destination == destination)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if let Some(editor) = view.editor.as_mut() {
                        editor.destination = destination;
                    }
                    cx.notify();
                }))
        });
        let repeat = editor.repeat;
        let timed = matches!(
            repeat,
            Repeat::Once | Repeat::Daily | Repeat::Weekly | Repeat::Monthly
        );
        let zoned = !matches!(repeat, Repeat::Minutes | Repeat::Hours);
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(field("Title", &editor.title))
            .child(Textarea::new(&editor.prompt))
            .child(div().flex().flex_wrap().gap(px(4.0)).children(repeats))
            .when(repeat == Repeat::Once, |form| {
                form.child(field("Date", &editor.date))
            })
            .when(repeat == Repeat::Weekly, |form| {
                form.child(div().flex().flex_wrap().gap(px(4.0)).children(days))
            })
            .when(repeat == Repeat::Monthly, |form| {
                form.child(field("Day of month", &editor.month_day))
            })
            .when(matches!(repeat, Repeat::Minutes | Repeat::Hours), |form| {
                form.child(field(
                    if repeat == Repeat::Minutes {
                        "Every (minutes)"
                    } else {
                        "Every (hours)"
                    },
                    &editor.every,
                ))
            })
            .when(repeat == Repeat::Custom, |form| {
                form.child(field("Cron (5 fields)", &editor.cron))
            })
            .when(timed, |form| {
                form.child(field("Time (HH:MM)", &editor.time))
            })
            .when(zoned, |form| form.child(field("Time zone", &editor.zone)))
            .child(div().flex().flex_wrap().gap(px(4.0)).children(destinations))
            .child(self.actions(editor, cx))
            .into_any_element()
    }

    fn actions(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let savable = editor.savable(cx);
        let dirty = editor.dirty(cx);
        // What the list holds now: pausing, running and deleting act on that.
        let entry = self
            .entries
            .iter()
            .find(|e| Some(e.task.id.as_str()) == editor.id())
            .cloned();
        let stale = editor.stale;
        let buttons = div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .child(
                Button::new("task-save")
                    .primary()
                    .small()
                    .label("Save")
                    .disabled(stale || savable != Ok(true))
                    .on_click(cx.listener(|view, _, _, cx| view.save(cx))),
            )
            .when(stale, |row| {
                row.child(
                    Button::new("task-review")
                        .outline()
                        .small()
                        .label("Review with my edits")
                        .on_click(cx.listener(|view, _, window, cx| view.review(window, cx))),
                )
            })
            .children(entry.map(|entry| {
                let status = board::state(&entry, now());
                let active = entry.task.active;
                let id = entry.task.id.clone();
                let queued = board::is_queued(&id);
                let (run, delete) = (id.clone(), id);
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(
                        Button::new("task-pause")
                            .outline()
                            .small()
                            .label(if active { "Pause" } else { "Resume" })
                            .disabled(dirty || status == board::State::Ended)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.set_active(&entry, !active, cx);
                            })),
                    )
                    .child(
                        Button::new("task-run")
                            .outline()
                            .small()
                            .label(if queued { "Queued" } else { "Run now" })
                            .disabled(dirty || queued)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                board::ask_to_run(&run);
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new("task-delete")
                            .outline()
                            .danger()
                            .small()
                            .label("Delete…")
                            .disabled(dirty)
                            .on_click(cx.listener(move |_, _, window, cx| {
                                Self::delete(delete.clone(), window, cx);
                            })),
                    )
            }));
        let note = match savable {
            Err(why) => Some(why),
            Ok(_) if stale => Some("This task changed since you opened it.".to_owned()),
            Ok(true) if dirty => {
                Some("Save or close before pausing, running or deleting.".to_owned())
            }
            Ok(_) => None,
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .children(note.map(muted))
            .child(buttons)
    }
}
