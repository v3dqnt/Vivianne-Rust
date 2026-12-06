//! Which side the sidebar is on, and the keyboard shortcuts.

use serde::Serialize;

use crate::saved::layout_prefs::{self, Side};
use crate::saved::shortcuts;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LayoutPage {
    pub sidebar_side: Side,
    pub shortcuts: Vec<shortcuts::Row>,
}

#[must_use]
pub fn read() -> LayoutPage {
    let saved = layout_prefs::get();
    LayoutPage {
        sidebar_side: saved.sidebar_side,
        shortcuts: shortcuts::table(&saved),
    }
}

/// # Errors
/// A word that is neither side, or a failed write.
pub fn set_sidebar_side(word: &str) -> Result<(), String> {
    let side =
        Side::parse(word).ok_or_else(|| format!("The sidebar goes left or right, not {word}."))?;
    let mut layout = layout_prefs::get();
    layout.sidebar_side = side;
    layout_prefs::store(layout)
}
