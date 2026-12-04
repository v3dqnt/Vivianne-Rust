//! How the app looks, as chosen on Settings, Appearance: the mode, the interface size, the room between messages and
//! the width of the conversation. Read once at startup and kept in memory, since drawing asks on every frame.

use std::sync::{PoisonError, RwLock};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

/// When the chat draws charts (and the other visual cards) rather than describing numbers in words.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visuals {
    #[default]
    Helps,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Width {
    Narrow,
    #[default]
    Normal,
    Wide,
}

/// The interface sizes offered, as a share of the normal one.
pub const SCALE_MIN: f32 = 0.8;
pub const SCALE_MAX: f32 = 1.4;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub mode: Mode,
    pub scale: f32,
    pub density: Density,
    pub width: Width,
    pub visuals: Visuals,
}

impl Appearance {
    const NORMAL: Self = Self {
        mode: Mode::Dark,
        scale: 1.0,
        density: Density::Comfortable,
        width: Width::Normal,
        visuals: Visuals::Helps,
    };

    /// Whether to draw dark, given what the system is set to.
    #[must_use]
    pub fn dark(self, system_dark: bool) -> bool {
        match self.mode {
            Mode::Dark => true,
            Mode::Light => false,
            Mode::System => system_dark,
        }
    }

    /// The interface size, inside what is offered.
    #[must_use]
    pub fn scale(self) -> f32 {
        if self.scale.is_nan() {
            return 1.0;
        }
        self.scale.clamp(SCALE_MIN, SCALE_MAX)
    }

    /// The widest the conversation column grows.
    #[must_use]
    pub fn column_max(self) -> f32 {
        let normal = crate::theme::COLUMN_MAX;
        let wide = match self.width {
            Width::Narrow => normal - 120.0,
            Width::Normal => normal,
            Width::Wide => normal + 200.0,
        };
        // Bigger text keeps about the same number of characters on a line.
        wide * self.scale()
    }

    /// The room between messages.
    #[must_use]
    pub fn gap(self) -> f32 {
        match self.density {
            Density::Comfortable => crate::theme::GAP,
            Density::Compact => crate::theme::GAP / 2.0,
        }
    }
}

impl Default for Appearance {
    fn default() -> Self {
        Self::NORMAL
    }
}

/// Reads a saved choice one value at a time. One this build cannot read (written by a newer one, or damaged) falls
/// back on its own, so it never costs the rest of the file the choice is kept in.
pub(crate) fn lenient<'de, D: Deserializer<'de>>(from: D) -> Result<Appearance, D::Error> {
    fn read<T: DeserializeOwned>(saved: &Value, key: &str, into: &mut T) {
        if let Ok(value) = T::deserialize(&saved[key]) {
            *into = value;
        }
    }
    let saved = Value::deserialize(from)?;
    let mut look = Appearance::default();
    if saved.is_object() {
        read(&saved, "mode", &mut look.mode);
        read(&saved, "scale", &mut look.scale);
        read(&saved, "density", &mut look.density);
        read(&saved, "width", &mut look.width);
        read(&saved, "visuals", &mut look.visuals);
    }
    Ok(look)
}

static HELD: RwLock<Appearance> = RwLock::new(Appearance::NORMAL);

#[must_use]
pub fn get() -> Appearance {
    *HELD.read().unwrap_or_else(PoisonError::into_inner)
}

/// Reads what was chosen before. Called once, as the app starts.
pub fn restore() {
    hold(crate::ui_state::load().appearance);
}

fn hold(look: Appearance) {
    *HELD.write().unwrap_or_else(PoisonError::into_inner) = look;
}

/// Takes a new choice and remembers it.
pub fn set(look: Appearance) {
    hold(look);
    crate::ui_state::save_appearance(look);
}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
