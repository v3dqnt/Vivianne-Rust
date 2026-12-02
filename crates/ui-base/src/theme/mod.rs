//! The look `DESIGN.md` describes. Every colour comes from [`palette`], derived from background, accent and
//! contrast; screens read it while drawing and pick none of their own. Structure comes from layout, surface steps
//! and hairlines, never from shadows or translucency.
//!
//! [`apply`] gives Kit's theme the same colours so its components (text input, markdown, buttons, dialogs) match
//! the parts we draw ourselves.

// Colours are written as the usual six-digit hex, not 0x0011_1214.
#![allow(clippy::unreadable_literal)]

mod derive;
mod syntax;

use std::sync::{Arc, LazyLock, PoisonError, RwLock};

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontFeatures, FontWeight, Hsla, Rgba, div, px, rgb};

pub use derive::{Palette, Seed, derive};

/// Behind a dialog, whatever the theme.
pub const SCRIM: u32 = 0x00_00_00;

static CURRENT: LazyLock<RwLock<Palette>> = LazyLock::new(|| RwLock::new(derive(Seed::default())));

/// The colours to draw with now.
#[must_use]
pub fn palette() -> Palette {
    *CURRENT.read().unwrap_or_else(PoisonError::into_inner)
}

/// Tabs and the selected segment.
pub const RADIUS_TAB: f32 = 6.0;
/// Buttons, inputs, rows and code blocks.
pub const RADIUS_CONTROL: f32 = 8.0;
/// Cards, bubbles and menus.
pub const RADIUS_SURFACE: f32 = 12.0;
/// The composer and dialogs. GPUI has no corner smoothing, so these are plain circular arcs.
pub const RADIUS_COMPOSER: f32 = 16.0;

/// Gap between transcript rows.
pub const GAP: f32 = 16.0;
/// Side padding of the transcript and composer.
pub const SIDE_PAD: f32 = 32.0;
/// Reading width of the chat column: about 75 characters of body text.
pub const COLUMN_MAX: f32 = 720.0;

/// The type scale. Hierarchy comes from weight and colour first, size second.
pub const TEXT_XS: f32 = 12.0;
pub const TEXT_SM: f32 = 13.0;
pub const TEXT_BASE: f32 = 15.0;
pub const TEXT_LG: f32 = 17.0;
pub const TEXT_TITLE: f32 = 28.0;

pub const MONO: &str = if cfg!(windows) { "Consolas" } else { "Menlo" };
/// The app's typeface (see `assets`); the platform's own font fills in for a character it does not have.

#[must_use]
pub fn color(hex: u32) -> Rgba {
    rgb(hex)
}

fn hsla(hex: u32) -> Hsla {
    Hsla::from(rgb(hex))
}

/// A section label: capitals in the secondary face, small and quiet. One to three words, never a sentence.
pub fn label(text: &str) -> Div {
    div()
        .font_family(crate::assets::ALTERNATE_FAMILY)
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color(palette().ink_subtle))
        .child(text.to_uppercase())
}

/// Digits of equal width, so a count that updates in place does not shift.
#[must_use]
pub fn tabular_figures() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

fn soft(hex: u32, alpha: f32) -> Hsla {
    Hsla {
        a: alpha,
        ..hsla(hex)
    }
}

/// Gives Kit the palette.
pub fn apply(cx: &mut App) {
    let p = palette();
    let mode = if p.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    Theme::update(cx, |theme| {
        let colors = &mut theme.colors;
        colors.background = hsla(p.canvas);
        colors.title_bar = hsla(p.canvas);
        colors.foreground = hsla(p.ink);
        colors.muted_foreground = hsla(p.ink_muted);
        colors.sidebar_foreground = hsla(p.ink_muted);
        colors.muted = hsla(p.recess);
        colors.border = hsla(p.hairline);
        colors.title_bar_border = hsla(p.hairline);
        colors.sidebar_border = hsla(p.hairline);
        colors.input = hsla(p.hairline_strong);
        colors.popover = hsla(p.surface_2);
        colors.secondary = hsla(p.surface_2);
        colors.secondary_hover = hsla(p.surface_3);
        colors.accent = hsla(p.surface_3);
        colors.sidebar_accent = hsla(p.surface_3);
        colors.accent_foreground = hsla(p.ink);
        colors.sidebar_accent_foreground = hsla(p.ink);
        colors.sidebar = hsla(p.sidebar);
        colors.list_active = hsla(p.surface_2);
        colors.list_active_border = hsla(p.accent_text);
        colors.ring = hsla(p.accent_text);
        colors.caret = hsla(p.accent_text);
        colors.link = hsla(p.accent_text);
        colors.link_hover = hsla(p.accent_text);
        colors.link_active = hsla(p.accent_text);
        // Switches, checks and sliders.
        colors.primary = hsla(p.accent);
        colors.primary_hover = hsla(p.accent);
        colors.primary_active = hsla(p.accent);
        colors.slider_bar = hsla(p.accent);
        colors.primary_foreground = hsla(p.on_accent);
        // The primary button takes the text colour.
        colors.button_primary = hsla(p.primary);
        colors.button_primary_hover = hsla(p.primary_hover);
        colors.button_primary_active = hsla(p.primary_pressed);
        colors.button_primary_foreground = hsla(p.on_primary);
        // A destructive button is a secondary one with red text.
        colors.button_danger = hsla(p.surface_2);
        colors.button_danger_hover = hsla(p.surface_3);
        colors.button_danger_active = hsla(p.surface_3);
        colors.button_danger_foreground = hsla(p.danger);
        // The diff lines take the theme's two, so a chosen pair replaces them here.
        let (added, removed) = crate::diff_prefs::get().replaced().unwrap_or((p.success, p.danger));
        colors.danger = hsla(removed);
        colors.success = hsla(added);
        colors.overlay = soft(SCRIM, 0.55);
        colors.selection = soft(p.accent, 0.35);
        theme.shadow = false;
        theme.radius = px(RADIUS_CONTROL);
        theme.radius_lg = px(RADIUS_SURFACE);
        theme.font_family = crate::assets::family().into();
        theme.mono_font_family = MONO.into();
        if p.dark
            && let Some(code) = syntax::dark()
        {
            theme.highlight_theme = code;
        }
    });
}

/// How a row looks while it is pressed: one surface step deeper than under the pointer, so hover, press and rest each
/// look different.
#[must_use]
pub fn pressed(style: gpui_kit::StyleRefinement) -> gpui_kit::StyleRefinement {
    style.bg(color(palette().surface_3))
}
