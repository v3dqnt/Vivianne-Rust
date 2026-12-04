//! The pull request dialog of the Git tab. Its words can be written from the branch's commits by the model the
//! thread uses. (Committing is on the Changes page.)

use gpui_kit::base::Disableable as _;
use gpui_kit::base::input::{Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Window, div, px};
use serde_json::json;
use vivianne_tools::git::{self, Direction};
use vivianne_ui_base::error::error_text;

use super::ui::{github, muted};
use crate::theme;

#[derive(Debug, Clone)]
pub enum ComposeEvent {
    /// It went through: what to say about it.
    Done(String),
}

pub struct Compose {
    branch: String,
    /// The branch is pushed first.
    needs_push: bool,
    root: String,
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    base: Entity<InputState>,
    draft: bool,
    writing: bool,
    saving: bool,
    error: Option<String>,
}

impl EventEmitter<ComposeEvent> for Compose {}

impl Compose {
    pub fn new(
        branch: String,
        needs_push: bool,
        root: String,
        base: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Title"));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(6, 14)
                .placeholder("## What\n- …\n\n## Why\n…\n\n## Testing\n…")
        });
        let base = cx.new(|cx| InputState::new(window, cx).default_value(base.to_owned()));
        Self {
            branch,
            needs_push,
            root,
            title,
            body,
            base,
            draft: false,
            writing: false,
            saving: false,
            error: None,
        }
    }

    /// Opens the dialog over the window; `on_done` hears how it ended.
    pub fn open(
        branch: String,
        needs_push: bool,
        root: String,
        base: &str,
        window: &mut Window,
        cx: &mut gpui_kit::App,
        on_done: impl Fn(&str, &mut gpui_kit::App) + 'static,
    ) {
        let entity = cx.new(|cx| Self::new(branch, needs_push, root, base, window, cx));
        cx.subscribe(&entity, move |_compose, ComposeEvent::Done(text), cx| {
            on_done(text, cx)
        })
        .detach();
        window.open_dialog(cx, move |dialog, _window, _cx| {
            dialog
                .title("Open a pull request")
                .w(px(540.0))
                .child(entity.clone())
        });
    }

    /// Asks the model to write the title and body from the branch's commits.
    fn write(&mut self, cx: &mut Context<Self>) {
        if self.writing {
            return;
        }
        self.writing = true;
        self.error = None;
        let view = cx.entity().downgrade();
        let base = self.base.read(cx).value().to_string();
        vivianne_ui_base::suggest::write(
            cx,
            self.root.clone(),
            true,
            base,
            self.branch.clone(),
            move |answer, cx| {
                view.update(cx, |this, cx| {
                    this.writing = false;
                    match answer {
                        Ok((title, body)) => this.fill(&title, &body, cx),
                        Err(e) => this.error = Some(e),
                    }
                    cx.notify();
                })
                .ok();
            },
        );
        cx.notify();
    }

    fn fill(&mut self, title: &str, body: &str, cx: &mut Context<Self>) {
        let (title, body) = (title.to_owned(), body.to_owned());
        let (t, b) = (self.title.clone(), self.body.clone());
        // Setting a value needs the window, so it is done on the next frame's update.
        cx.defer(move |cx| {
            if let Some(window) = cx.active_window() {
                window
                    .update(cx, |_, window, cx| {
                        t.update(cx, |t, cx| t.set_value(title, window, cx));
                        b.update(cx, |b, cx| b.set_value(body, window, cx));
                    })
                    .ok();
            }
        });
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_owned();
        let body = self.body.read(cx).value().trim().to_owned();
        if title.is_empty() || self.saving {
            return;
        }
        self.saving = true;
        self.error = None;
        let root = self.root.clone();
        let view = cx.entity().downgrade();
        let _ = window;
        let (branch, needs_push) = (self.branch.clone(), self.needs_push);
        let (base, draft) = (self.base.read(cx).value().to_string(), self.draft);
        crate::backend::run(
            cx,
            async move {
                if needs_push {
                    git::sync(&root, Direction::Push).await?;
                }
                let made = github(root, "/repos/{repo}/pulls".to_owned(), "POST", Some(json!({ "title": title, "body": body, "head": branch, "base": base, "draft": draft })), false).await?;
                Ok(format!(
                    "Opened pull request #{}",
                    super::ui::n(&made, "number")
                ))
            },
            move |answer, cx| Self::finish(&view, answer, cx),
        );
        cx.notify();
    }

    fn finish(
        view: &gpui_kit::WeakEntity<Self>,
        answer: Result<String, String>,
        cx: &mut gpui_kit::App,
    ) {
        let closing = answer.is_ok();
        view.update(cx, |this, cx| {
            this.saving = false;
            match answer {
                Ok(text) => cx.emit(ComposeEvent::Done(text)),
                Err(e) => this.error = Some(e),
            }
            cx.notify();
        })
        .ok();
        if closing && let Some(window) = cx.active_window() {
            window
                .update(cx, |_, window, cx| window.close_dialog(cx))
                .ok();
        }
    }
}

impl Render for Compose {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_send = !self.title.read(cx).value().is_empty() && !self.saving;
        let submit_label = if self.needs_push {
            "Push and open"
        } else {
            "Open pull request"
        };
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .font_family(theme::MONO)
                            .text_size(theme::rem(theme::TEXT_SM))
                            .child(self.branch.clone()),
                    )
                    .child(muted("into"))
                    .child(div().w(px(120.0)).child(Input::new(&self.base).small()))
                    .children(
                        self.needs_push
                            .then(|| muted("· the branch is pushed first")),
                    ),
            )
            .child(Input::new(&self.title))
            .child(Textarea::new(&self.body))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        Button::new("compose-write")
                            .ghost()
                            .small()
                            .disabled(self.writing)
                            .label(if self.writing {
                                "Writing…"
                            } else {
                                "Write it from the commits"
                            })
                            .on_click(cx.listener(|this, _e, _w, cx| this.write(cx))),
                    )
                    .child(
                        Checkbox::new("compose-draft")
                            .label("Draft")
                            .checked(self.draft)
                            .on_click(cx.listener(|this, checked: &bool, _w, cx| {
                                this.draft = *checked;
                                cx.notify();
                            })),
                    ),
            )
            .children(self.error.clone().map(error_text))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .child(
                        Button::new("compose-cancel")
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(|_e, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("compose-submit")
                            .primary()
                            .small()
                            .disabled(!can_send)
                            .label(submit_label)
                            .on_click(cx.listener(|this, _e, window, cx| this.submit(window, cx))),
                    ),
            )
    }
}
