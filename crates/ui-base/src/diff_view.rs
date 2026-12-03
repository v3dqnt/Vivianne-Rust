//! A unified diff made ready to draw, for every page that shows one.

use gpui_kit::component::diff::{DiffFile, DiffMode, DiffState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity};

/// The diff of `patch`, or nothing when it holds no change the Kit can read.
pub fn diff_view(patch: &str, cx: &mut App) -> Option<Entity<DiffState>> {
    let prefs = crate::diff_prefs::get();
    let hidden = prefs.hide_whitespace.then(|| crate::diff_prefs::hide_whitespace(patch));
    let files = DiffFile::parse(hidden.as_deref().unwrap_or(patch))
        .ok()
        .filter(|files| !files.is_empty())?;
    let paths: Vec<String> = files.iter().map(|f| f.path().to_string()).collect();
    Some(cx.new(|cx| {
        let mut state = DiffState::new(files, cx);
        if prefs.side_by_side {
            state.set_mode(DiffMode::Split, cx);
        }
        if prefs.folded {
            for path in &paths {
                state.set_file_collapsed(path, true, cx);
            }
        }
        state
    }))
}
