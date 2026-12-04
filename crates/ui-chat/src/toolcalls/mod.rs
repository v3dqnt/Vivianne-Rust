//! One tool call in the transcript: a header (what ran, on what, how it went)
//! and, below it, a view made for that tool's output. Click the header to fold it.

mod bodies;
use vivianne_host::chat::toolcalls as parse;

use gpui_kit::component::Size;
use gpui_kit::component::{Icon, IconName, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, Context, Hsla, SharedString, div, px, rgb};

use super::ChatView;
use super::items::ToolItem;
use super::motion::{conceal, reveal};
use vivianne_ui_base::focus::Reachable as _;

/// About how tall an open result is: the bodies hold themselves to 260 pixels and a line or two of their own.
const BODY_HEIGHT: f32 = 320.0;
use crate::theme::{self, color};
use vivianne_ui_base::text::{bytes, plural};
use vivianne_ui_base::tip::clipped;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tone {
    Plain,
    Good,
    Bad,
}

struct Header {
    icon: IconName,
    verb: &'static str,
    /// What it ran on: a path, a pattern, a command.
    target: String,
    chip: Option<(String, Tone)>,
}

/// One call. `open` shows its result; `moving` is set while it is opening (`true`) or closing.
pub fn render(tool: &ToolItem, open: bool, moving: Option<bool>, cx: &mut Context<ChatView>) -> AnyElement {
    let header = header_of(tool);
    let running = tool.output.is_none();
    let id = tool.id.clone();
    let row = div()
        .id(SharedString::from(format!("tool-{}", tool.id)))
        .flex()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(theme::RADIUS_CONTROL))
        .cursor_pointer()
        .hover(|style| style.bg(color(theme::palette().surface_2)))
        .active(theme::pressed)
        .reachable()
        .text_size(theme::rem(theme::TEXT_SM))
        .on_click(cx.listener(move |chat, _event, _window, cx| chat.toggle_tool(&id, cx)))
        .child(icon_slot(&header, running))
        .child(
            div()
                .text_color(color(theme::palette().ink_muted))
                .child(header.verb),
        )
        .child(
            clipped(format!("tool-target-{}", tool.id), header.target)
                .font_family(theme::MONO)
                .text_size(theme::rem(12.0)),
        )
        .children(chip(header.chip.as_ref(), running))
        .child(div().flex_1())
        .child(
            Icon::new(if open {
                IconName::ChevronDown
            } else {
                IconName::ChevronRight
            })
            .size_3()
            .text_color(color(theme::palette().ink_muted)),
        );
    // Closing keeps the result on screen until it has folded away.
    let body = ((open || moving == Some(false)) && !running)
        .then(|| bodies::render(tool))
        .flatten()
        .map(|body| {
            let body = div().px(px(10.0)).pb(px(10.0)).child(body);
            let id = format!("tool-body-{}", tool.id);
            match moving {
                Some(true) => reveal(id, body, BODY_HEIGHT),
                Some(false) => conceal(id, body, BODY_HEIGHT),
                None => body.into_any_element(),
            }
        });
    div()
        .flex()
        .flex_col()
        .rounded(px(theme::RADIUS_SURFACE))
        .border_1()
        .border_color(color(theme::palette().hairline))
        .bg(color(theme::palette().surface_1))
        .child(row)
        .children(body)
        .into_any_element()
}

fn icon_slot(header: &Header, running: bool) -> AnyElement {
    if running {
        return vivianne_ui_base::motion::spinner(Size::Small, Some(Hsla::from(rgb(theme::palette().accent_text))));
    }
    Icon::new(header.icon.clone())
        .size_4()
        .text_color(color(theme::palette().ink_muted))
        .into_any_element()
}

fn chip(chip: Option<&(String, Tone)>, running: bool) -> Option<AnyElement> {
    let (text, tone) = match (chip, running) {
        (_, true) => ("Running…".to_owned(), Tone::Plain),
        (Some((text, tone)), false) => (text.clone(), *tone),
        (None, false) => return None,
    };
    let text_color = match tone {
        Tone::Plain => theme::palette().ink_muted,
        Tone::Good => theme::palette().success,
        Tone::Bad => theme::palette().danger,
    };
    Some(
        div()
            .flex_none()
            .px(px(8.0))
            .py(px(1.0))
            .rounded_full()
            .bg(color(theme::palette().surface_3))
            .text_size(theme::rem(11.0))
            .text_color(color(text_color))
            .child(text)
            .into_any_element(),
    )
}

fn arg<'a>(tool: &'a ToolItem, key: &str) -> Option<&'a str> {
    tool.args[key].as_str().filter(|s| !s.is_empty())
}

fn detail_u64(tool: &ToolItem, key: &str) -> Option<u64> {
    tool.details.as_ref()?[key].as_u64()
}

fn detail_str<'a>(tool: &'a ToolItem, key: &str) -> Option<&'a str> {
    tool.details.as_ref()?[key]
        .as_str()
        .filter(|s| !s.is_empty())
}


/// The desktop tools in the words a person would use: "Clicked @s1:e5", "Looked at Notepad". What a tool returned is
/// never shown here (it is private, and the transcript folds it); only whether it worked.
fn desktop_header(tool: &ToolItem) -> Header {
    let name = tool
        .name
        .strip_prefix(vivianne_core::COMPUTER_PREFIX)
        .unwrap_or(&tool.name);
    let app = arg(tool, "app")
        .or_else(|| arg(tool, "title"))
        .map(str::to_owned);
    let target_ref = arg(tool, "ref_id").map(str::to_owned);
    let (verb, target) = match name {
        "snapshot" => ("Looked at", app.unwrap_or_else(|| "the desktop".to_owned())),
        "find" => ("Searched", app.unwrap_or_else(|| "an app".to_owned())),
        "get" | "is" => ("Read", target_ref.unwrap_or_default()),
        "screenshot" => (
            "Screenshot of",
            app.unwrap_or_else(|| "the screen".to_owned()),
        ),
        "click" => ("Clicked", target_ref.unwrap_or_default()),
        "right_click" => ("Right-clicked", target_ref.unwrap_or_default()),
        "type" => ("Typed into", target_ref.unwrap_or_default()),
        "set_value" | "clear" => ("Changed", target_ref.unwrap_or_default()),
        "press" => ("Pressed", arg(tool, "combo").unwrap_or_default().to_owned()),
        "launch" => ("Opened", app.unwrap_or_default()),
        "close_app" => ("Closed", app.unwrap_or_default()),
        "list_windows" | "list_apps" => ("Listed", "windows and apps".to_owned()),
        "focus_window" => ("Focused", app.unwrap_or_default()),
        "wait" => ("Waited", app.unwrap_or_default()),
        other => ("Desktop", other.replace('_', " ")),
    };
    let ok = tool
        .output
        .as_deref()
        .and_then(|o| serde_json::from_str::<serde_json::Value>(o).ok())
        .map(|j| j["ok"] == true);
    Header {
        icon: IconName::Bot,
        verb,
        target,
        chip: ok
            .map(|good| {
                if good {
                    ("Worked".to_owned(), Tone::Good)
                } else {
                    ("Didn't work".to_owned(), Tone::Bad)
                }
            })
            .or(Some(("Desktop".to_owned(), Tone::Plain))),
    }
}

/// The site of a web address, for a row that says where the agent went: `https://a.test/x?y` is `a.test`.
fn site(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_owned()
}

/// The browser tools in the words a person would use: "Opened a.test", "Clicked @e3". The page's own words are never
/// shown here; only where the agent went and what it did to the page.
fn browser_header(tool: &ToolItem) -> Header {
    let name = tool
        .name
        .strip_prefix(vivianne_core::BROWSER_PREFIX)
        .unwrap_or(&tool.name);
    let selector = arg(tool, "selector").unwrap_or_default().to_owned();
    let (verb, target) = match name {
        "open" => ("Opened", site(arg(tool, "url").unwrap_or_default())),
        "read" => ("Read", site(arg(tool, "url").unwrap_or_default())),
        "snapshot" => ("Looked at", "the page".to_owned()),
        "click" => ("Clicked", selector),
        "fill" | "type" => ("Typed into", selector),
        "press" => ("Pressed", arg(tool, "key").unwrap_or_default().to_owned()),
        "select" | "check" | "uncheck" => ("Changed", selector),
        "scroll" => ("Scrolled", "the page".to_owned()),
        "back" | "forward" | "reload" => ("Went", name.to_owned()),
        "find" => ("Searched", arg(tool, "text").unwrap_or_default().to_owned()),
        "close" => ("Closed", "the browser".to_owned()),
        other => ("Browser", other.replace('_', " ")),
    };
    Header {
        icon: IconName::Bot,
        verb,
        target,
        chip: Some(("Browser".to_owned(), Tone::Plain)),
    }
}

/// A flat match: one arm per tool, so it stays one long function.
#[allow(clippy::too_many_lines)]
fn header_of(tool: &ToolItem) -> Header {
    let path = arg(tool, "path").unwrap_or(".").to_owned();
    let plain = |chip: Option<String>| chip.map(|c| (c, Tone::Plain));
    let mut header = match tool.name.as_str() {
        "read" => {
            let (lines, shown) = (detail_u64(tool, "lines"), detail_u64(tool, "shown"));
            let chip = match (lines, shown) {
                (Some(l), Some(s)) if s < l => Some(format!("{s} of {l} lines")),
                (Some(l), _) => Some(plural(l, "line", "lines")),
                _ => None,
            };
            Header {
                icon: IconName::FileText,
                verb: "Read",
                target: path,
                chip: plain(chip),
            }
        }
        "ls" => Header {
            icon: IconName::FolderOpen,
            verb: "Listed",
            target: path,
            chip: plain(detail_u64(tool, "entries").map(|n| plural(n, "entry", "entries"))),
        },
        "grep" => {
            let partial = tool
                .details
                .as_ref()
                .is_some_and(|d| d["scan_capped"] == true);
            let chip = detail_u64(tool, "matches").map(|n| {
                format!(
                    "{}{}",
                    plural(n, "match", "matches"),
                    if partial { ", partial" } else { "" }
                )
            });
            let pattern = arg(tool, "pattern").unwrap_or_default();
            Header {
                icon: IconName::Search,
                verb: "Searched",
                target: format!("/{pattern}/"),
                chip: plain(chip),
            }
        }
        "glob" => {
            let count = tool
                .output
                .as_deref()
                .and_then(parse::glob)
                .map(|g| g.paths.len() as u64);
            Header {
                icon: IconName::Search,
                verb: "Found files",
                target: arg(tool, "pattern").unwrap_or_default().to_owned(),
                chip: plain(count.map(|n| plural(n, "file", "files"))),
            }
        }
        "code_search" => {
            let mode = if tool.details.as_ref().is_some_and(|d| d["semantic"] == true) {
                "semantic"
            } else {
                "keyword"
            };
            Header {
                icon: IconName::Search,
                verb: "Searched code",
                target: arg(tool, "query").unwrap_or_default().to_owned(),
                chip: plain(
                    detail_u64(tool, "results")
                        .map(|n| format!("{}, {mode}", plural(n, "result", "results"))),
                ),
            }
        }
        "repo_clone" => Header {
            icon: IconName::Github,
            verb: "Repository",
            target: detail_str(tool, "repository")
                .or(arg(tool, "repository"))
                .unwrap_or_default()
                .to_owned(),
            chip: plain(detail_str(tool, "status").map(str::to_owned)),
        },
        "repo_overview" => Header {
            icon: IconName::LayoutDashboard,
            verb: "Overview",
            target: detail_str(tool, "repository").map_or(path, str::to_owned),
            chip: plain(detail_str(tool, "packageManager").map(str::to_owned)),
        },
        "diagnostics" => {
            let chip = tool.output.as_deref().map(|o| match parse::diagnostics(o) {
                parse::Problems::Clean(_) => ("No problems".to_owned(), Tone::Good),
                parse::Problems::Unchecked(_) => ("Not checked".to_owned(), Tone::Plain),
                parse::Problems::Found(lines) => {
                    (plural(lines.len() as u64, "line", "lines"), Tone::Bad)
                }
            });
            Header {
                icon: IconName::TriangleAlert,
                verb: "Checked",
                target: path,
                chip,
            }
        }
        "lsp" => {
            let operation = arg(tool, "operation").unwrap_or("query");
            let at = arg(tool, "path").map(|p| {
                format!(
                    " {p}{}",
                    tool.args["line"]
                        .as_u64()
                        .map_or(String::new(), |l| format!(":{l}"))
                )
            });
            Header {
                icon: IconName::Network,
                verb: "Language server",
                target: format!("{operation}{}", at.unwrap_or_default()),
                chip: None,
            }
        }
        // A coding agent connected over ACP has its commands called "bash".
        "shell" | "bash" => {
            let code = tool.details.as_ref().and_then(|d| d["exit_code"].as_i64());
            let chip = code.map(|c| {
                (
                    format!("exit {c}"),
                    if c == 0 { Tone::Good } else { Tone::Bad },
                )
            });
            Header {
                icon: IconName::SquareTerminal,
                verb: "Ran",
                target: arg(tool, "command").unwrap_or_default().to_owned(),
                chip,
            }
        }
        "write" => Header {
            icon: IconName::File,
            verb: "Wrote",
            target: path,
            chip: plain(detail_u64(tool, "bytes").map(|n| bytes(n))),
        },
        "edit" => Header {
            icon: IconName::Replace,
            verb: "Edited",
            target: path,
            chip: None,
        },
        other if other.starts_with(vivianne_core::COMPUTER_PREFIX) => desktop_header(tool),
        other if other.starts_with(vivianne_core::BROWSER_PREFIX) => browser_header(tool),
        other => Header {
            icon: IconName::Bot,
            verb: "Used",
            target: other.to_owned(),
            chip: None,
        },
    };
    if tool.is_error {
        header.chip = Some(("Failed".to_owned(), Tone::Bad));
    }
    header
}
