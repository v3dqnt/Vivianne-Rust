//! The look the person chose: what it means in numbers, and that it is kept.

use gpui::TestAppContext;

use super::*;
use crate::theme;

fn chosen(mode: Mode, scale: f32, density: Density, width: Width) -> Appearance {
    Appearance { mode, scale, density, width, ..Appearance::default() }
}

#[test]
fn visual_replies_help_unless_the_person_chose_otherwise() {
    assert_eq!(Appearance::default().visuals, Visuals::Helps);
}

#[test]
fn the_visual_reply_choice_is_kept_and_a_value_this_build_cannot_read_costs_only_itself() {
    let dir = std::env::temp_dir().join(format!("viv-visuals-{}", std::process::id()));
    let path = dir.join("viv-ui-state.json");
    let look = Appearance { visuals: Visuals::Never, width: Width::Wide, ..Appearance::default() };
    crate::ui_state::save_appearance_at(&path, look);
    assert_eq!(crate::ui_state::read_at(&path).appearance, look);

    std::fs::write(&path, r#"{"appearance":{"visuals":"sometimes","width":"wide","scale":1.2}}"#).expect("written");
    let read = crate::ui_state::read_at(&path).appearance;
    assert_eq!(read, Appearance { visuals: Visuals::Helps, width: Width::Wide, scale: 1.2, ..Appearance::default() });
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn nothing_chosen_looks_as_the_app_always_has() {
    let look = Appearance::default();
    assert!(look.dark(false), "dark is the default, whatever the system says");
    assert_eq!(look.scale(), 1.0);
    assert_eq!(look.column_max(), 720.0);
    assert_eq!(look.gap(), 16.0);
}

#[test]
fn light_and_the_systems_choice_are_followed() {
    let mut look = Appearance { mode: Mode::Light, ..Appearance::default() };
    assert!(!look.dark(true));
    look.mode = Mode::System;
    assert!(look.dark(true));
    assert!(!look.dark(false));
}

#[test]
fn density_width_and_size_change_the_conversation_column() {
    let look = chosen(Mode::Dark, 1.0, Density::Compact, Width::Narrow);
    assert_eq!((look.gap(), look.column_max()), (8.0, 600.0));
    assert_eq!(chosen(Mode::Dark, 1.0, Density::Compact, Width::Wide).column_max(), 920.0);
    // Bigger text keeps about the same number of characters on a line.
    assert_eq!(chosen(Mode::Dark, 1.25, Density::Compact, Width::Narrow).column_max(), 750.0);
}

#[test]
fn a_size_outside_what_the_control_offers_is_brought_back_inside() {
    for (given, kept) in [(0.1, 0.8), (9.0, 1.4), (f32::NAN, 1.0), (1.1, 1.1)] {
        let look = Appearance { scale: given, ..Appearance::default() };
        assert_eq!(look.scale(), kept, "{given}");
    }
}

#[test]
fn what_was_chosen_is_read_back_and_an_older_file_still_reads() {
    let dir = std::env::temp_dir().join(format!("viv-appearance-{}", std::process::id()));
    let path = dir.join("viv-ui-state.json");
    let look = chosen(Mode::Light, 1.2, Density::Compact, Width::Wide);
    crate::ui_state::save_appearance_at(&path, look);
    assert_eq!(crate::ui_state::read_at(&path).appearance, look);

    std::fs::write(&path, r#"{"threads":{}}"#).expect("written");
    assert_eq!(crate::ui_state::read_at(&path).appearance, Appearance::default());
    // A value this build cannot read costs that value alone: not the others, not what else the file remembers.
    let newer = r#"{"model":["p","m"],"banners":{"w":"b.png"},"appearance":{"mode":"sepia","scale":null,"width":"wide"}}"#;
    std::fs::write(&path, newer).expect("written");
    let state = crate::ui_state::read_at(&path);
    assert_eq!(state.model, Some(("p".to_owned(), "m".to_owned())));
    assert_eq!(state.banners.get("w").map(String::as_str), Some("b.png"));
    assert_eq!(state.appearance, Appearance { width: Width::Wide, ..Appearance::default() });
    std::fs::write(&path, r#"{"model":["p","m"],"appearance":7}"#).expect("written");
    assert!(crate::ui_state::read_at(&path).model.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn light_draws_dark_words_on_a_light_ground() {
    let light = Appearance { mode: Mode::Light, ..Appearance::default() };
    let colours = theme::palette_for(light, true);
    assert!(!colours.dark);
    assert!(theme::contrast(colours.ink, colours.canvas) >= 7.0);
    assert!(theme::palette_for(Appearance::default(), false).dark);
}

/// Only the test's own app is touched: nothing is read from disk and the colours other tests draw with stay.
#[gpui::test]
fn a_choice_recolours_and_resizes_the_toolkit(cx: &mut TestAppContext) {
    use gpui_kit::component::{ActiveTheme as _, Theme};
    cx.update(gpui_kit::component::init);
    let look = Appearance { mode: Mode::Light, scale: 1.25, ..Appearance::default() };
    let (dark, size) = cx.update(|cx| {
        theme::apply_palette(theme::palette_for(look, true), look, None, cx);
        let theme: &Theme = cx.theme();
        (theme.mode.is_dark(), theme.font_size)
    });
    assert!(!dark);
    assert_eq!(size, gpui::px(20.0));
}
