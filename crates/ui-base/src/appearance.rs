//! What an [`Appearance`] means in the old screens' sizes. The choice itself is `vivianne_host::saved::appearance`.

pub use vivianne_host::saved::appearance::*;

/// Sizes in this interface's pixels.
pub trait AppearanceLayout {
    /// The widest the conversation column grows.
    fn column_max(self) -> f32;
    /// The room between messages.
    fn gap(self) -> f32;
}

impl AppearanceLayout for Appearance {
    fn column_max(self) -> f32 {
        let normal = crate::theme::COLUMN_MAX;
        let wide = match self.width {
            Width::Narrow => normal - 120.0,
            Width::Normal => normal,
            Width::Wide => normal + 200.0,
        };
        // Bigger text keeps about the same number of characters on a line.
        wide * self.scale()
    }

    fn gap(self) -> f32 {
        match self.density {
            Density::Comfortable => crate::theme::GAP,
            Density::Compact => crate::theme::GAP / 2.0,
        }
    }
}

#[cfg(test)]
#[path = "appearance_tests.rs"]
mod tests;
