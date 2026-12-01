//! What the side panel held, now where each is used: the Files page, the part above the message box, the terminal,
//! the trace, and the performance view in Settings.

mod activity;
pub mod browser;
mod changes;
/// The debug session view. Not shown anywhere since the side panel went.
#[allow(dead_code)]
mod debugger;
pub mod dock;
mod file_icons;
mod files;
#[allow(dead_code)]
mod git;
pub mod history;
pub mod performance;
pub(crate) mod terminal;
mod trace;

pub use trace::TraceView;

use gpui_kit::prelude::*;
use gpui_kit::{SharedString, div};

use crate::theme::{self, color};

fn muted(text: impl Into<SharedString>) -> gpui_kit::Div {
    div()
        .text_color(color(theme::palette().ink_muted))
        .child(text.into())
}
