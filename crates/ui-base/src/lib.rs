//! What every screen of the app stands on: the theme, the icons and logos and fonts, the shared background runtime, the
//! saved interface state, the frame meter, the notifications and the paired-project view. It has no screen of its own,
//! so it changes rarely, and the crates above it are rebuilt without it.

pub mod appearance;
pub mod assets;
pub mod backend;
pub mod brand;
#[cfg(test)]
mod caret_tests;
pub mod confirm;
pub mod counts;
pub use vivianne_host::saved::{diff_prefs, layout_prefs, picture, profile, ui_state};
pub use vivianne_host::characters;
pub use vivianne_host::dates;
pub use vivianne_host::explore;
pub use vivianne_host::chat::demo;
pub mod diff_view;
pub mod error;
pub mod focus;
pub mod icons;
pub mod logos;
pub mod motion;
pub use vivianne_host::notify;
pub mod pair;
pub mod perf;
pub mod shortcuts;
pub mod requests;
pub mod suggest;
pub use vivianne_host::text;
pub use vivianne_host::usage;
pub mod tip;
pub mod theme;
pub use vivianne_host::worst;
pub use vivianne_host::machines;
pub use vivianne_host::settings;
pub use vivianne_host::panels;
pub use vivianne_host::source;
