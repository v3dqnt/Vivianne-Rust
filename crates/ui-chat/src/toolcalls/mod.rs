//! One tool call in the transcript: a header (what ran, on what, how it went)
//! and, below it, a view made for that tool's output. Click the header to fold it.

mod bodies;
use vivianne_host::chat::headers::{Header, Symbol, Tone, header_of};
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
use vivianne_ui_base::tip::clipped;

fn icon_of(symbol: Symbol) -> IconName {
    match symbol {
        Symbol::Bot => IconName::Bot,
        Symbol::Dashboard => IconName::LayoutDashboard,
        Symbol::File => IconName::File,
        Symbol::FileText => IconName::FileText,
        Symbol::FolderOpen => IconName::FolderOpen,
        Symbol::Github => IconName::Github,
        Symbol::Network => IconName::Network,
        Symbol::Replace => IconName::Replace,
        Symbol::Search => IconName::Search,
        Symbol::Terminal => IconName::SquareTerminal,
        Symbol::Warning => IconName::TriangleAlert,
    }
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
    Icon::new(icon_of(header.symbol))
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

fn detail_str<'a>(tool: &'a ToolItem, key: &str) -> Option<&'a str> {
    tool.details.as_ref()?[key].as_str().filter(|s| !s.is_empty())
}
