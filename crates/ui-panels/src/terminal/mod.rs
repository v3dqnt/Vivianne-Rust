//! The Terminal tab: a real shell in the project folder.

use std::ops::Range;
use std::path::Path;

use futures::StreamExt as _;
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, FocusHandle, FontWeight, HighlightStyle, Hsla, KeyDownEvent, MouseButton, ScrollEvent,
    StyledText, UnderlineStyle, Window, div, px, rgb,
};

use crate::theme::{self, color};
use vivianne_ui_base::panels::terminal::keys::{Press, bytes_for};
use vivianne_ui_base::panels::terminal::screen::{self, Rgb, Span, fold_line};
use vivianne_ui_base::panels::terminal::session::{Screen, Session, Signal};

/// Drawn size of one character and one line, at the 12 px terminal font.
const CELL_WIDTH: f32 = 6.9;
const LINE_HEIGHT: f32 = 16.0;
/// Height of the panel under the page that holds it, and what in that is not terminal: its title and padding.
pub const PANEL_HEIGHT: f32 = 260.0;
const PANEL_CHROME: f32 = 44.0;
const SIDE_CHROME: f32 = 16.0;
const START_COLUMNS: u16 = 48;
const START_LINES: u16 = 24;

pub struct TerminalView {
    session: Result<Session, String>,
    ended: bool,
    focus: FocusHandle,
    /// A size the view keeps, for a terminal with a window of its own (it does not follow the window).
    fixed: bool,
    /// The width of what stands beside the panel.
    beside: f32,
}

impl TerminalView {
    pub fn new(root: &Path, cx: &mut Context<Self>) -> Self {
        Self::open(root, None, (START_COLUMNS, START_LINES), false, cx)
    }

    /// A terminal of a fixed size that runs `command` first, for a window of its own.
    pub fn running(
        root: &Path,
        command: &str,
        (columns, lines): (u16, u16),
        cx: &mut Context<Self>,
    ) -> Self {
        Self::open(root, Some(command), (columns, lines), true, cx)
    }

    fn open(
        root: &Path,
        command: Option<&str>,
        (columns, lines): (u16, u16),
        fixed: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let session = match Session::start(root, columns, lines, command) {
            Ok((session, signals)) => {
                Self::listen(signals, cx);
                Ok(session)
            }
            Err(why) => Err(why),
        };
        Self {
            session,
            ended: false,
            focus: cx.focus_handle(),
            fixed,
            beside: 0.0,
        }
    }

    /// Whether the shell has exited.
    pub fn ended(&self) -> bool {
        self.ended
    }

    /// Says how much of the window's width is taken beside the panel.
    pub fn set_beside(&mut self, beside: f32, cx: &mut Context<Self>) {
        if (self.beside - beside).abs() > f32::EPSILON {
            self.beside = beside;
            cx.notify();
        }
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    /// Redraws when the shell prints, answers its queries, and notes when it ends.
    fn listen(
        mut signals: futures::channel::mpsc::UnboundedReceiver<Signal>,
        cx: &mut Context<Self>,
    ) {
        cx.spawn(async move |this, cx| {
            while let Some(first) = signals.next().await {
                let mut batch = vec![first];
                while let Ok(more) = signals.try_recv() {
                    batch.push(more);
                }
                if this
                    .update(cx, |terminal, cx| terminal.apply(batch, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    fn apply(&mut self, signals: Vec<Signal>, cx: &mut Context<Self>) {
        for signal in signals {
            match signal {
                Signal::Redraw => {}
                Signal::Reply(text) => {
                    if let Ok(session) = &self.session {
                        session.write(text.into_bytes());
                    }
                }
                Signal::Exited => self.ended = true,
            }
        }
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Ok(session) = &self.session else { return };
        let stroke = &event.keystroke;
        let press = Press {
            key: &stroke.key,
            text: stroke.key_char.as_deref(),
            ctrl: stroke.modifiers.control,
            alt: stroke.modifiers.alt,
            shift: stroke.modifiers.shift,
        };
        if let Some(bytes) = bytes_for(&press) {
            session.scroll_to_bottom();
            session.write(bytes);
            cx.stop_propagation();
        }
    }

    fn scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let Ok(session) = &self.session else { return };
        let moved = f32::from(event.delta.pixel_delta(px(LINE_HEIGHT)).y) / LINE_HEIGHT;
        #[allow(clippy::cast_possible_truncation)]
        let lines = moved.round() as i32;
        if lines != 0 {
            session.scroll(lines);
            cx.notify();
        }
    }

    /// Keeps the shell's idea of its size in step with the window.
    fn fit(&mut self, window: &Window) {
        if self.fixed {
            return;
        }
        let Ok(session) = &mut self.session else {
            return;
        };
        let width = f32::from(window.viewport_size().width);
        let columns = (width - self.beside - SIDE_CHROME) / CELL_WIDTH;
        let lines = (PANEL_HEIGHT - PANEL_CHROME) / LINE_HEIGHT;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        session.resize(columns.max(2.0) as u16, lines.max(1.0) as u16);
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.fit(window);
        let body = match &self.session {
            Ok(session) => screen_lines(&session.screen()).into_any_element(),
            Err(why) => div()
                .text_color(color(theme::palette().danger))
                .child(why.clone())
                .into_any_element(),
        };
        div()
            .id("terminal")
            .key_context("Terminal")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|terminal, event: &KeyDownEvent, _window, cx| {
                terminal.key_down(event, cx)
            }))
            .on_scroll(
                cx.listener(|terminal, event: &ScrollEvent, _window, cx| {
                    terminal.scroll(event, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|terminal, _event, window, cx| window.focus(&terminal.focus, cx)),
            )
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .p(px(6.0))
            .rounded(px(theme::RADIUS_CONTROL))
            .bg(color(theme::palette().recess))
            .font_family(theme::MONO)
            .text_size(theme::rem(12.0))
            .line_height(px(LINE_HEIGHT))
            .child(body)
            .children(self.ended.then(|| {
                div()
                    .pt(px(6.0))
                    .text_color(color(theme::palette().ink_muted))
                    .child("The shell has ended. Hide and show the terminal to start another.")
            }))
    }
}

fn screen_lines(screen: &Screen) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .children(screen.lines.iter().map(|cells| {
            let (text, spans) = fold_line(cells);
            let text = if text.is_empty() {
                " ".to_owned()
            } else {
                text
            };
            let highlights: Vec<(Range<usize>, HighlightStyle)> = spans
                .iter()
                .map(|span| (span.range.clone(), style_of(span)))
                .collect();
            div()
                .h(px(LINE_HEIGHT))
                .whitespace_nowrap()
                .child(StyledText::new(text).with_highlights(highlights))
        }))
}

fn style_of(span: &Span) -> HighlightStyle {
    HighlightStyle {
        // What the program left at the default follows the theme.
        color: Some(if span.fg == screen::DEFAULT_FG {
            color(theme::palette().ink).into()
        } else {
            hsla(span.fg)
        }),
        background_color: span.bg.map(|bg| {
            if bg == screen::DEFAULT_BG {
                color(theme::palette().recess).into()
            } else {
                hsla(bg)
            }
        }),
        font_weight: span.bold.then_some(FontWeight::BOLD),
        underline: span.underline.then(|| UnderlineStyle {
            thickness: px(1.0),
            color: None,
            wavy: false,
        }),
        ..HighlightStyle::default()
    }
}

fn hsla((r, g, b): Rgb) -> Hsla {
    rgb((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).into()
}
