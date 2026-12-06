//! The sidebar's side and the keyboard shortcuts the person changed, kept in `agent/viv-layout.json`. Read once at
//! startup and held in memory, since drawing asks on every frame. A missing or unreadable file is an empty one, and a
//! value this build cannot read falls back on its own, so it never costs the others.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{PoisonError, RwLock};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    #[default]
    Left,
    Right,
}

impl Side {
    /// The word `viv-layout.json` and the Settings dropdown use.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    /// Whether the sidebar is laid out before the page, which puts it on the left.
    #[must_use]
    pub fn sidebar_first(self) -> bool {
        self == Self::Left
    }
}

/// What the person changed. A shortcut is listed only when it differs from its default.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct Layout {
    pub sidebar_side: Side,
    /// By shortcut id, the keys as the table keeps them, for example `Mod+Shift+N`.
    pub shortcuts: BTreeMap<String, String>,
}

impl<'de> Deserialize<'de> for Layout {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let saved = Value::deserialize(from)?;
        let mut layout = Self::default();
        if let Some(side) = saved["sidebar_side"].as_str().and_then(Side::parse) {
            layout.sidebar_side = side;
        }
        if let Some(keys) = saved["shortcuts"].as_object() {
            for (id, text) in keys {
                if let Some(text) = text.as_str() {
                    layout.shortcuts.insert(id.clone(), text.to_owned());
                }
            }
        }
        Ok(layout)
    }
}

fn file() -> std::path::PathBuf {
    vivianne_ai::paths::viv_home_path(&["agent", "viv-layout.json"])
}

#[must_use]
pub fn read_at(path: &Path) -> Layout {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn write_at(path: &Path, layout: &Layout) -> Result<(), String> {
    vivianne_ai::paths::write_json_atomic(path, layout)
}

static HELD: RwLock<Option<Layout>> = RwLock::new(None);

/// What the app is using now.
#[must_use]
pub fn get() -> Layout {
    HELD.read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
        .unwrap_or_default()
}

/// Reads what was saved before. Called once, as the app starts.
pub fn restore() {
    hold(read_at(&file()));
}

fn hold(layout: Layout) {
    *HELD.write().unwrap_or_else(PoisonError::into_inner) = Some(layout);
}

/// Takes a new layout, uses it and saves it.
pub fn store(layout: Layout) -> Result<(), String> {
    write_at(&file(), &layout)?;
    hold(layout);
    Ok(())
}

#[cfg(test)]
#[path = "layout_prefs_tests.rs"]
mod tests;
