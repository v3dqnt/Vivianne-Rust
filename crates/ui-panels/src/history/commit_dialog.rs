//! The commit box: a message, written from the diff by the thread's model when asked, then the commit of what is
//! staged, or of everything when nothing is staged.

use gpui_kit::base::Disableable as _;
use gpui_kit::base::input::{Textarea, TextareaState};
use gpui_kit::component::Sizable as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, EventEmitter, Window, div, px};
use vivianne_tools::git::{self, worktree};
use vivianne_ui_base::error::error_text;
use vivianne_ui_base::motion;

use crate::muted;
use crate::theme;

/// The longest first line that reads well in a log.
const SUMMARY: usize = 72;

#[derive(Debug, Clone)]
struct Done;

struct CommitBox {
    root: String,
    staged_only: bool,
    title: Entity<InputState>,
    body: Entity<TextareaState>,
    writing: bool,
    saving: bool,
    error: Option<String>,
}

impl EventEmitter<Done> for CommitBox {}

/// Opens the box over the window; `done` runs after the commit went through.
pub(super) fn open(
    root: String,
    staged_only: bool,
    window: &mut Window,
    cx: &mut gpui_kit::App,
    done: impl Fn(&mut gpui_kit::App) + 'static,
) {
    let heading = if staged_only {
        "Commit the staged files"
    } else {
        "Commit all changes"
    };
    let entity = cx.new(|cx| CommitBox::new(root, staged_only, window, cx));
    cx.subscribe(&entity, move |_box, Done, cx| done(cx)).detach();
    window.open_dialog(cx, move |dialog, _window, _cx| {
        dialog.title(heading).w(px(540.0)).child(entity.clone())
    });
}

impl CommitBox {
    fn new(root: String, staged_only: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let title = cx.new(|cx| InputState::new(window, cx).placeholder("Fix the login timeout"));
        let body = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 14)
                .placeholder("Details (optional)")
        });
        Self {
            root,
            staged_only,
            title,
            body,
            writing: false,
            saving: false,
            error: None,
        }
    }

    /// Asks the model to write the message from the changes.
    fn write(&mut self, cx: &mut Context<Self>) {
        if self.writing {
            return;
        }
        self.writing = true;
        self.error = None;
        let view = cx.entity().downgrade();
        vivianne_ui_base::suggest::write(
            cx,
            self.root.clone(),
            false,
            String::new(),
            String::new(),
            move |answer, cx| {
                view.update(cx, |this, cx| {
                    this.writing = false;
                    match answer {
                        Ok((title, body)) => this.fill(title, body, cx),
                        Err(e) => this.error = Some(e),
                    }
                    cx.notify();
                })
                .ok();
            },
        );
        cx.notify();
    }

    fn fill(&mut self, title: String, body: String, cx: &mut Context<Self>) {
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

    fn submit(&mut self, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_owned();
        let body = self.body.read(cx).value().trim().to_owned();
        if title.is_empty() || self.saving {
            return;
        }
        self.saving = true;
        self.error = None;
        let message = if body.is_empty() {
            title
        } else {
            format!("{title}\n\n{body}")
        };
        let (root, staged_only, view) = (self.root.clone(), self.staged_only, cx.entity().downgrade());
        crate::backend::run(
            cx,
            async move {
                if staged_only {
                    worktree::commit_staged(&root, &message).await
                } else {
                    git::commit(&root, &message, None).await
                }
            },
            move |answer, cx| {
                let closing = answer.is_ok();
                view.update(cx, |this, cx| {
                    this.saving = false;
                    match answer {
                        Ok(_) => cx.emit(Done),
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
            },
        );
        cx.notify();
    }
}

impl Render for CommitBox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let title_len = self.title.read(cx).value().chars().count();
        let can_send = title_len > 0 && !self.saving;
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(muted(if self.staged_only {
                "Only the files you staged are committed."
            } else {
                "Nothing is staged, so every changed file is committed."
            }))
            .child(Input::new(&self.title))
            .children(
                (title_len > SUMMARY)
                    .then(|| muted(format!("{title_len} characters: keep it under {SUMMARY}"))),
            )
            .child(Textarea::new(&self.body))
            .child(
                div().flex().items_center().gap(px(12.0)).child(
                    Button::new("commit-write")
                        .ghost()
                        .small()
                        .disabled(self.writing)
                        .label(if self.writing {
                            "Writing\u{2026}"
                        } else {
                            "Write it from the changes"
                        })
                        .on_click(cx.listener(|this, _e, _w, cx| this.write(cx))),
                ),
            )
            .children(self.saving.then(|| motion::busy("Committing\u{2026}")))
            .children(self.error.clone().map(error_text))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .text_size(theme::rem(theme::TEXT_SM))
                    .child(
                        Button::new("commit-cancel")
                            .ghost()
                            .small()
                            .label("Cancel")
                            .on_click(|_e, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("commit-submit")
                            .primary()
                            .small()
                            .disabled(!can_send)
                            .label("Commit")
                            .on_click(cx.listener(|this, _e, _w, cx| this.submit(cx))),
                    ),
            )
    }
}
