//! What a run is doing right now: a line above the message box that says it in words with the time it has
//! taken, and the row that shows the model's reasoning as it comes.

use vivianne_ui_base::appearance::AppearanceLayout as _;
use std::collections::HashSet;
use std::time::Instant;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::{IconName, Sizable as _, Size};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, SharedString, div, px, relative};
use vivianne_runtime::AgentEvent;

use super::ChatView;
use super::items::Item;
use crate::theme::{self, color};

/// The lines of reasoning shown while it is still coming, when the row has not been opened.
const TAIL_LINES: usize = 4;
const TAIL_CHARS: usize = 400;
const NAME_CHARS: usize = 60;
const KEY: &str = "thought-";

/// When the run began, and the retry it is waiting out.
#[derive(Debug, Default)]
pub struct Working {
    since: Option<Instant>,
    retry: Option<(u32, u32)>,
}

impl Working {
    pub fn start() -> Self {
        Self {
            since: Some(Instant::now()),
            retry: None,
        }
    }

    /// Whether this is still the run a clock began with, for a clock that has to stop when another takes its
    /// place. The first look remembers the run.
    pub fn is_still(&self, first: &mut Option<Option<Instant>>) -> bool {
        *first.get_or_insert(self.since) == self.since
    }

    /// A retry lasts until the run says anything else.
    pub fn saw(&mut self, event: &AgentEvent) {
        self.retry = match event {
            AgentEvent::Retrying {
                attempt,
                max_attempts,
                ..
            } => Some((*attempt, *max_attempts)),
            _ => None,
        };
    }
}

/// What the run is doing, from what it has shown so far.
fn state(items: &[Item], retry: Option<(u32, u32)>) -> String {
    if items
        .iter()
        .any(|i| matches!(i, Item::Approval { answer: None, .. }))
    {
        return "Waiting for your approval".to_owned();
    }
    if let Some((attempt, of)) = retry {
        return format!("The model didn't answer, trying again ({attempt} of {of})");
    }
    // A call still without a result, since the last thing the person said.
    let running = items
        .iter()
        .rev()
        .take_while(|i| !matches!(i, Item::User(_)))
        .find_map(|i| match i {
            Item::Tool(tool) if tool.output.is_none() => Some(tool.name.as_str()),
            _ => None,
        });
    if let Some(name) = running {
        let name: String = name.replace('_', " ").chars().take(NAME_CHARS).collect();
        return format!("Running {name}");
    }
    match items.last() {
        Some(Item::Thought(_)) => "Thinking",
        Some(Item::Assistant(_)) => "Writing",
        _ => "Waiting for the model",
    }
    .to_owned()
}

fn took(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds}s"),
        _ => format!("{}m {:02}s", seconds / 60, seconds % 60),
    }
}

pub fn line(working: &Working, items: &[Item]) -> AnyElement {
    let seconds = working.since.map_or(0, |at| at.elapsed().as_secs());
    div()
        .w_full()
        .max_w(px(vivianne_ui_base::appearance::get().column_max()))
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(4.0))
        .text_size(theme::rem(theme::TEXT_SM))
        .text_color(color(theme::palette().ink_muted))
        .child(vivianne_ui_base::motion::spinner(Size::XSmall, None))
        .child(div().min_w_0().truncate().child(state(items, working.retry)))
        .child(
            div()
                .flex_none()
                .text_color(color(theme::palette().ink_subtle))
                .child(took(seconds)),
        )
        .into_any_element()
}

/// The transcript row a reasoning key names.
pub fn row_of(key: &str) -> Option<usize> {
    key.strip_prefix(KEY)?.parse().ok()
}

/// The last few lines of `text`.
fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let last = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    let skip = last.chars().count().saturating_sub(TAIL_CHARS);
    last.chars().skip(skip).collect()
}

/// The model's reasoning: its latest lines while it thinks, then one line that opens to all of it.
pub fn reasoning(
    index: usize,
    text: &str,
    live: bool,
    open: &HashSet<String>,
    cx: &mut Context<ChatView>,
) -> AnyElement {
    let key = format!("{KEY}{index}");
    let opened = open.contains(&key);
    let said = if opened {
        Some(vivianne_runtime::secrets::mask(text))
    } else {
        live.then(|| tail(&vivianne_runtime::secrets::mask(text)))
    };
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div().flex().child(
                Button::new(SharedString::from(key.clone()))
                    .ghost()
                    .xsmall()
                    .icon(if opened {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .label(if live { "Thinking" } else { "Reasoning" })
                    .on_click(cx.listener(move |chat, _e, _window, cx| chat.toggle_tool(&key, cx))),
            ),
        )
        .children(said.map(|said| {
            div()
                .w_full()
                .min_w_0()
                .pl(px(12.0))
                .border_l_2()
                .border_color(color(theme::palette().hairline))
                .whitespace_normal()
                .text_size(theme::rem(theme::TEXT_SM))
                .line_height(relative(1.55))
                .text_color(color(theme::palette().ink_muted))
                .child(said)
        }))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::items::ToolItem;

    fn tool(output: Option<&str>) -> Item {
        Item::Tool(ToolItem {
            id: "c".into(),
            name: "run_command".into(),
            args: json!({}),
            output: output.map(str::to_owned),
            is_error: false,
            details: None,
        })
    }

    #[test]
    fn a_clock_stops_when_another_run_takes_the_place_of_its_own() {
        let first = Working::start();
        let mut clock = None;
        assert!(first.is_still(&mut clock));
        assert!(first.is_still(&mut clock));
        let next = Working {
            since: first.since.map(|at| at + std::time::Duration::from_millis(1)),
            retry: None,
        };
        assert!(!next.is_still(&mut clock));
        assert!(!Working::default().is_still(&mut clock));
    }

    #[test]
    fn the_line_says_what_is_being_waited_for() {
        let asked = Item::User("go".into());
        let mut items = vec![asked.clone()];
        assert_eq!(state(&items, None), "Waiting for the model");
        items.push(Item::Thought("hm".into()));
        assert_eq!(state(&items, None), "Thinking");
        items.push(tool(None));
        assert_eq!(state(&items, None), "Running run command");
        assert!(state(&items, Some((2, 5))).ends_with("(2 of 5)"));
        items.push(Item::Approval {
            id: "a".into(),
            title: "t".into(),
            answer: None,
        });
        assert_eq!(state(&items, None), "Waiting for your approval");
        // A call left unanswered by an earlier, stopped turn is not running now.
        let later = [tool(None), asked, Item::Assistant("hi".into())];
        assert_eq!(state(&later, None), "Writing");
    }

    #[test]
    fn a_retry_is_forgotten_at_the_next_event() {
        let mut working = Working::start();
        working.saw(&AgentEvent::Retrying {
            attempt: 1,
            max_attempts: 3,
            delay: std::time::Duration::ZERO,
            reason: String::new(),
        });
        assert_eq!(working.retry, Some((1, 3)));
        working.saw(&AgentEvent::Text("a".into()));
        assert_eq!(working.retry, None);
    }

    #[test]
    fn the_tail_is_the_last_lines_and_time_reads_plainly() {
        assert_eq!(tail("a\n\nb\nc\nd\ne"), "b\nc\nd\ne");
        assert_eq!(tail(&"é".repeat(1000)).chars().count(), TAIL_CHARS);
        assert_eq!((took(9), took(125)), ("9s".to_owned(), "2m 05s".to_owned()));
    }
}
