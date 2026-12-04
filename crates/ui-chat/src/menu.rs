//! The text box with its `@` and `/` menu. What is offered comes from `vivianne_runtime::mentions`; this draws it and
//! takes the keys while it is open, so Enter picks instead of sending.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::base::input::{Enter, Escape, IndentInline, MoveDown, MoveUp};
use gpui_kit::component::input::{Textarea, TextareaState};
use gpui_kit::prelude::*;
use gpui_kit::{
    Context, Entity, EventEmitter, ScrollHandle, SharedString, Subscription, Window, div, px,
};
use vivianne_providers::acp::{self, AgentCommand};
use vivianne_runtime::mentions::{self, Command, Completer, Pick, Stop, Token};

use crate::theme::{self, color};

pub struct MenuBox {
    input: Entity<TextareaState>,
    completer: Option<Arc<Completer>>,
    /// The project and thread the completer is for.
    pointed: Option<(PathBuf, String)>,
    token: Option<Token>,
    /// The coding agent in use, and the commands it offered last time.
    agent: Option<String>,
    remembered: Vec<AgentCommand>,
    picks: Vec<Pick>,
    scroll: ScrollHandle,
    selected: usize,
    /// Where the token the person closed with Escape starts: it stays closed.
    dismissed: Option<usize>,
    /// The search under way, stopped when another starts.
    search: Stop,
    asked: u64,
    _input: Subscription,
}

/// A `/` command was picked.
impl EventEmitter<Command> for MenuBox {}

impl MenuBox {
    pub fn new(input: Entity<TextareaState>, cx: &mut Context<Self>) -> Self {
        // Observed, not only `Change`: the cursor moving away and the box being cleared after a send count too.
        let events = cx.observe(&input, |menu, _input, cx| menu.refresh(cx));
        Self {
            input,
            completer: None,
            pointed: None,
            token: None,
            agent: None,
            remembered: Vec::new(),
            picks: Vec::new(),
            scroll: ScrollHandle::new(),
            selected: 0,
            dismissed: None,
            search: Stop::new(),
            asked: 0,
            _input: events,
        }
    }

    /// Says whose files and conversations `@` offers.
    pub fn point_at(&mut self, folder: &Path, thread: &str) {
        if self
            .pointed
            .as_ref()
            .is_some_and(|(f, t)| f == folder && t == thread)
        {
            return;
        }
        self.pointed = Some((folder.to_path_buf(), thread.to_owned()));
        self.completer = Some(Arc::new(Completer::new(folder, thread)));
    }

    /// Says which coding agent's commands `/` offers; `None` for Vivianne's own agent.
    pub fn use_agent(&mut self, agent: Option<&str>, cx: &mut Context<Self>) {
        if self.agent.as_deref() == agent {
            return;
        }
        self.agent = agent.map(str::to_owned);
        self.remembered.clear();
        let Some(agent) = self.agent.clone() else {
            return;
        };
        let read = cx.background_executor().spawn({
            let agent = agent.clone();
            async move { acp::known_commands(&agent) }
        });
        cx.spawn(async move |this, cx| {
            let known = read.await;
            this.update(cx, |menu, _| {
                if menu.agent.as_ref() == Some(&agent) {
                    menu.remembered = known;
                }
            })
            .ok();
        })
        .detach();
    }

    /// Everything `/` offers: the agent's own commands, as its running session lists them or as it did last time,
    /// then the app's.
    fn slash_picks(&self, query: &str) -> Vec<Pick> {
        let live = self.agent.as_ref().and_then(|agent| {
            let (_, thread) = self.pointed.as_ref()?;
            let info = vivianne_ui_base::backend::get()?
                .acp
                .session_info(thread, agent)?;
            Some(info.commands).filter(|c| !c.is_empty())
        });
        let mut picks = mentions::agent_commands(query, live.as_deref().unwrap_or(&self.remembered));
        picks.extend(mentions::commands(query));
        picks
    }

    #[cfg(test)]
    pub fn labels(&self) -> Vec<String> {
        self.picks.iter().map(|p| p.label.clone()).collect()
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.search.stop();
        self.asked += 1;
        self.token = None;
        if !self.picks.is_empty() {
            self.picks.clear();
            cx.notify();
        }
    }

    fn show(&mut self, picks: Vec<Pick>, cx: &mut Context<Self>) {
        self.selected = 0;
        self.scroll.scroll_to_item(0);
        self.picks = picks;
        cx.notify();
    }

    /// Reads the token at the cursor again and looks up what to offer for it.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let found = mentions::token(&input.value(), input.cursor());
        if found.as_ref().map(|t| t.start) != self.dismissed {
            self.dismissed = None;
        }
        let Some(token) = found.filter(|_| self.dismissed.is_none()) else {
            self.close(cx);
            return;
        };
        if self.token.as_ref() == Some(&token) {
            return;
        }
        // The picks of another `@` are not this one's.
        if self.token.as_ref().is_some_and(|t| t.start != token.start) {
            self.picks.clear();
            cx.notify();
        }
        self.search.stop();
        self.asked += 1;
        self.token = Some(token.clone());
        if token.command {
            self.show(self.slash_picks(&token.query), cx);
            return;
        }
        let Some(completer) = self.completer.clone() else {
            return;
        };
        let (stop, asked) = (Stop::new(), self.asked);
        self.search = stop.clone();
        // The search walks the project: off the UI thread.
        let found = cx
            .background_executor()
            .spawn(async move { completer.mentions(&token, &stop) });
        cx.spawn(async move |this, cx| {
            let picks = found.await;
            this.update(cx, |menu, cx| {
                if menu.asked == asked {
                    menu.show(picks, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn move_by(&mut self, down: bool, cx: &mut Context<Self>) {
        let count = self.picks.len();
        if count > 0 {
            let step = if down { 1 } else { count - 1 };
            self.selected = (self.selected + step) % count;
            self.scroll.scroll_to_item(row_of(&self.picks, self.selected));
            cx.notify();
        }
    }

    fn pick(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(pick), Some(token)) = (self.picks.get(index).cloned(), self.token.clone()) else {
            return;
        };
        let (text, cursor) = {
            let input = self.input.read(cx);
            (input.value().to_string(), input.cursor())
        };
        if cursor < token.start || cursor > text.len() {
            self.close(cx);
            return;
        }
        let (next, at) = mentions::apply(&text, &token, cursor, &pick.insert);
        self.close(cx);
        self.input.update(cx, |input, cx| {
            input.set_value(next, window, cx);
            input.set_selected_range(at..at, cx);
        });
        if let Some(command) = pick.command {
            cx.emit(command);
        }
        // An open folder goes on being completed.
        self.refresh(cx);
    }

    fn list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut group = None;
        let mut rows: Vec<gpui_kit::AnyElement> = Vec::new();
        for (index, pick) in self.picks.iter().enumerate() {
            if group != Some(pick.group) {
                group = Some(pick.group);
                rows.push(
                    div()
                        .px(px(8.0))
                        .pt(px(4.0))
                        .text_size(theme::rem(theme::TEXT_XS))
                        .text_color(color(theme::palette().ink_subtle))
                        .child(pick.group.title())
                        .into_any_element(),
                );
            }
            rows.push(
                div()
                    .id(SharedString::from(format!("pick-{index}")))
                    .flex()
                    .justify_between()
                    .gap(px(12.0))
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(7.0))
                    .when(index == self.selected, |row| {
                        row.bg(theme::color(theme::palette().surface_2))
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(color(theme::palette().ink))
                            .child(pick.label.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(color(theme::palette().ink_muted))
                            .child(pick.detail.clone()),
                    )
                    .on_click(cx.listener(move |menu, _e, window, cx| menu.pick(index, window, cx)))
                    .into_any_element(),
            );
        }
        div()
            .id("mention-menu")
            .max_h(px(260.0))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .pb(px(6.0))
            .border_b_1()
            .border_color(color(theme::palette().hairline))
            .text_size(theme::rem(theme::TEXT_SM))
            .children(rows)
    }
}

/// Where pick `index` is among the drawn rows, which include a title before each group.
fn row_of(picks: &[Pick], index: usize) -> usize {
    let titles = picks
        .iter()
        .take(index + 1)
        .enumerate()
        .filter(|(at, pick)| *at == 0 || picks[at - 1].group != pick.group)
        .count();
    index + titles
}

impl Render for MenuBox {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let open = !self.picks.is_empty();
        // The keys are the menu's only while it is open: caught on the way down, before the text box acts on them.
        div()
            .flex()
            .flex_col()
            .when(open, |boxed| {
                boxed
                    .capture_action(cx.listener(|menu, _: &MoveUp, _window, cx| {
                        cx.stop_propagation();
                        menu.move_by(false, cx);
                    }))
                    .capture_action(cx.listener(|menu, _: &MoveDown, _window, cx| {
                        cx.stop_propagation();
                        menu.move_by(true, cx);
                    }))
                    .capture_action(cx.listener(|menu, _: &Enter, window, cx| {
                        cx.stop_propagation();
                        menu.pick(menu.selected, window, cx);
                    }))
                    .capture_action(cx.listener(|menu, _: &IndentInline, window, cx| {
                        cx.stop_propagation();
                        menu.pick(menu.selected, window, cx);
                    }))
                    .capture_action(cx.listener(|menu, _: &Escape, _window, cx| {
                        cx.stop_propagation();
                        menu.dismissed = menu.token.as_ref().map(|t| t.start);
                        menu.close(cx);
                    }))
                    .child(self.list(cx))
            })
            .child(Textarea::new(&self.input).appearance(false))
    }
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
