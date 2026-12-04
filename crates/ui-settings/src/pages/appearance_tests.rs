//! What the Appearance page shows is what the app is drawn with.

use vivianne_ui_base::appearance::{Appearance, Density, Mode, Visuals, Width};

use super::{chosen, show};
use crate::values::Values;

#[test]
fn the_page_shows_what_was_chosen_and_says_it_back() {
    let look = Appearance {
        mode: Mode::System,
        scale: 1.2,
        density: Density::Compact,
        width: Width::Wide,
        visuals: Visuals::Always,
    };
    let mut values = Values::default();
    show(&mut values, look);
    assert_eq!(
        (values.mode.as_str(), values.chat_density.as_str(), values.chat_width.as_str(), values.visuals.as_str()),
        ("system", "compact", "wide", "always")
    );
    assert_eq!(chosen(&values), look);
}

#[test]
fn a_visual_reply_choice_the_page_offers_is_one_the_app_reads() {
    let mut values = Values::default();
    show(&mut values, Appearance::default());
    for (word, want) in [("helps", Visuals::Helps), ("always", Visuals::Always), ("never", Visuals::Never)] {
        values.visuals = word.to_owned();
        assert_eq!(chosen(&values).visuals, want, "{word}");
    }
}
