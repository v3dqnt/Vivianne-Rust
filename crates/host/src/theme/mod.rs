//! The look an interface draws with: every colour derived from a background, an accent and a contrast
//! (`DESIGN.md`, "Theme inputs"), the person's choices from Settings, Appearance, and the typefaces.

use serde::Serialize;

use crate::saved::appearance::{self, Appearance, Density, Width};

mod derive;
pub mod fonts;
pub mod motion;

pub use derive::{Palette, Seed, contrast_ratio, derive};

/// The ground a light theme is derived from.
const LIGHT_BACKGROUND: u32 = derive::SITE_LIGHT_BACKGROUND;

/// The colours a choice asks for, given what the system is set to.
#[must_use]
pub fn palette_for(look: Appearance, system_dark: bool) -> Palette {
    let seed = Seed::default();
    if look.dark(system_dark) {
        derive(seed)
    } else {
        derive(Seed {
            background: LIGHT_BACKGROUND,
            ..seed
        })
    }
}

macro_rules! colors {
    ($($name:ident),+) => {
        /// The palette as `#rrggbb` text. The names are `DESIGN.md`'s tokens.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "camelCase")]
        pub struct Colors {
            $(pub $name: String,)+
        }

        impl From<Palette> for Colors {
            fn from(palette: Palette) -> Self {
                Self { $($name: format!("#{:06x}", palette.$name),)+ }
            }
        }
    };
}

colors!(
    canvas,
    sidebar,
    recess,
    surface_1,
    surface_2,
    surface_3,
    hairline,
    hairline_strong,
    ink,
    ink_muted,
    ink_subtle,
    ink_disabled,
    accent,
    accent_text,
    on_accent,
    primary,
    primary_hover,
    primary_pressed,
    on_primary,
    success,
    warning,
    danger,
    diff_added,
    diff_removed
);

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub dark: bool,
    /// The interface size, as a share of the normal one.
    pub scale: f32,
    pub density: Density,
    pub width: Width,
    /// The family the app's text is set in.
    pub font: &'static str,
    /// The system asks for things to hold still.
    pub reduced_motion: bool,
    pub colors: Colors,
}

/// What to draw with now. `system_dark` counts only for a person who chose to match the system.
#[must_use]
pub fn look(system_dark: bool) -> Look {
    describe(appearance::get(), system_dark)
}

fn describe(chosen: Appearance, system_dark: bool) -> Look {
    let palette = palette_for(chosen, system_dark);
    Look {
        dark: palette.dark,
        scale: chosen.scale(),
        density: chosen.density,
        width: chosen.width,
        font: fonts::family(),
        reduced_motion: motion::reduced(),
        colors: palette.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saved::appearance::Mode;

    #[test]
    fn a_look_carries_the_design_colours_as_text_and_follows_the_chosen_mode() {
        let dark = describe(Appearance::default(), false);
        assert!(dark.dark);
        assert_eq!(dark.colors.canvas, "#09090b");
        assert_ne!(dark.colors.sidebar, dark.colors.canvas);
        let light = describe(
            Appearance {
                mode: Mode::Light,
                ..Appearance::default()
            },
            true,
        );
        assert!(!light.dark);
        assert_eq!(light.colors.canvas, "#cfd1d5");
        let system = Appearance {
            mode: Mode::System,
            ..Appearance::default()
        };
        assert!(describe(system, true).dark);
        assert!(!describe(system, false).dark);
    }
}
