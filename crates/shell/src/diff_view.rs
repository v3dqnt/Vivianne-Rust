//! A unified diff made ready to draw, for every page that shows one.

use gpui_kit::component::diff::{DiffFile, DiffState};
use gpui_kit::prelude::*;
use gpui_kit::{App, Entity};

/// The diff of `patch`, or nothing when it holds no change the Kit can read.
pub fn diff_view(patch: &str, cx: &mut App) -> Option<Entity<DiffState>> {
    let files = DiffFile::parse(patch)
        .ok()
        .filter(|files| !files.is_empty())?;
    Some(cx.new(|cx| DiffState::new(files, cx)))
}
