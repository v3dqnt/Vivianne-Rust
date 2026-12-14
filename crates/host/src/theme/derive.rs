//! Every UI colour from the inputs: background, accent, contrast, and the two inks the ramps run between.
//! `DESIGN.md`, "Theme inputs".

// Colours are written as the usual six-digit hex, not 0x0011_1214.
#![allow(clippy::unreadable_literal)]

const WHITE: u32 = 0xffffff;
const BLACK: u32 = 0;

/// What the person chooses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seed {
    pub background: u32,
    pub accent: u32,
    /// 0 (soft) to 1 (strong).
    pub contrast: f32,
    /// The lightest and darkest ink. Every grey is a mix toward one of them, so a tinted pair tints every step.
    pub light: u32,
    pub dark: u32,
}

/// The website's chrome: its page, its silver and the inks it writes in (`vivianne-site`, `globals.css`).
pub const SITE_DARK_BACKGROUND: u32 = 0x09090b;
pub const SITE_LIGHT_BACKGROUND: u32 = 0xcfd1d5;
const SITE_SILVER: u32 = 0xd9dbde;
const SITE_LIGHT_INK: u32 = 0xeef0f2;
const SITE_DARK_INK: u32 = 0x0e0f11;

impl Default for Seed {
    fn default() -> Self {
        Self {
            background: SITE_DARK_BACKGROUND,
            accent: SITE_SILVER,
            contrast: 0.5,
            light: SITE_LIGHT_INK,
            dark: SITE_DARK_INK,
        }
    }
}

/// The colours that follow, each `0xRRGGBB`. The names are `DESIGN.md`'s tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub canvas: u32,
    /// The left sidebar: a step behind the canvas, darker than it in either mode.
    pub sidebar: u32,
    pub recess: u32,
    pub surface_1: u32,
    pub surface_2: u32,
    pub surface_3: u32,
    pub hairline: u32,
    pub hairline_strong: u32,
    pub ink: u32,
    pub ink_muted: u32,
    pub ink_subtle: u32,
    /// For disabled controls only.
    pub ink_disabled: u32,
    pub accent: u32,
    pub accent_text: u32,
    pub on_accent: u32,
    pub primary: u32,
    pub primary_hover: u32,
    pub primary_pressed: u32,
    pub on_primary: u32,
    pub success: u32,
    pub warning: u32,
    pub danger: u32,
    pub diff_added: u32,
    pub diff_removed: u32,
}

/// `a` moved the part `t` of the way to `b`, per channel, rounded to nearest.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn mix(a: u32, b: u32, t: f64) -> u32 {
    [16, 8, 0].iter().fold(0, |out, shift| {
        let from = f64::from(a >> shift & 0xff);
        let to = f64::from(b >> shift & 0xff);
        out | ((from + (to - from) * t).round() as u32) << shift
    })
}

/// The WCAG contrast ratio of two colours.
#[must_use]
pub fn contrast_ratio(a: u32, b: u32) -> f64 {
    let lum = |c: u32| {
        let channel = |shift: u32| {
            let v = f64::from(c >> shift & 0xff) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `from`, moved toward `pole` in fiftieths until it has `min` contrast on every surface.
fn ensure(from: u32, pole: u32, on: &[u32], min: f64) -> u32 {
    (0..=50)
        .map(|i| mix(from, pole, f64::from(i) / 50.0))
        .find(|&c| on.iter().all(|&s| contrast_ratio(c, s) >= min))
        .unwrap_or(pole)
}

#[must_use]
pub fn derive(seed: Seed) -> Palette {
    let c = if seed.contrast.is_nan() {
        0.5
    } else {
        f64::from(seed.contrast).clamp(0.0, 1.0)
    };
    let k = 0.5 + c;
    let dark = contrast_ratio(seed.background, WHITE) >= contrast_ratio(seed.background, BLACK);
    let (pole, anti) = if dark {
        (seed.light, seed.dark)
    } else {
        (seed.dark, seed.light)
    };
    let canvas = ensure(seed.background, anti, &[pole], 12.0);
    let step = |t: f64| mix(canvas, pole, t * k);
    // Taste Code's ladder (`DESIGN.md`): one rung per step, flat, the page darker than the rail.
    let (recess, surface_1, surface_2, surface_3) = if dark {
        (step(0.034), step(0.06), step(0.094), step(0.125))
    } else {
        // A page darker than its ink lifts its first surface toward the ink, as the website's cards sit on its silver.
        let lifted = if contrast_ratio(canvas, anti) > 1.15 {
            mix(canvas, anti, 0.5)
        } else {
            step(0.012)
        };
        (step(0.02), lifted, step(0.04), step(0.075))
    };
    // The page is the darkest ground in the dark and the lightest in the light; the sidebar sits one clear step off it.
    let sidebar = if dark {
        mix(canvas, pole, 0.05)
    } else {
        mix(canvas, pole, 0.035)
    };
    let on = [canvas, sidebar, recess, surface_1, surface_2, surface_3];
    let text = |t: f64, min: f64| ensure(mix(canvas, pole, t), pole, &on, min);
    let ink = text(if dark { 0.957 } else { 0.88 }, 7.0);
    let status = |base: u32| ensure(base, pole, &on, 4.5);
    let (success, warning, danger) = if dark {
        (status(0x6fbf8e), status(0xf2c94c), status(0xe5687a))
    } else {
        (status(0x16803c), status(0x946800), status(0xbe123c))
    };
    let on_accent = if contrast_ratio(seed.accent, WHITE) >= contrast_ratio(seed.accent, BLACK) {
        WHITE
    } else {
        BLACK
    };
    Palette {
        dark,
        canvas,
        sidebar,
        recess,
        surface_1,
        surface_2,
        surface_3,
        hairline: step(if dark { 0.094 } else { 0.098 }),
        hairline_strong: step(if dark { 0.162 } else { 0.157 }),
        ink,
        ink_muted: text(
            if dark {
                0.60 + 0.16 * c
            } else {
                0.63 + 0.15 * c
            },
            7.0,
        ),
        ink_subtle: text(
            if dark {
                0.44 + 0.16 * c
            } else {
                0.51 + 0.16 * c
            },
            5.5,
        ),
        ink_disabled: mix(canvas, pole, 0.40),
        accent: seed.accent,
        accent_text: ensure(seed.accent, pole, &on, 4.5),
        on_accent,
        primary: ink,
        primary_hover: mix(ink, canvas, 0.08),
        primary_pressed: mix(ink, canvas, 0.16),
        on_primary: canvas,
        success,
        warning,
        danger,
        diff_added: mix(recess, success, 0.16),
        diff_removed: mix(recess, danger, 0.18),
    }
}

#[cfg(test)]
#[path = "derive_tests.rs"]
mod tests;
