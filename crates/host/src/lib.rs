//! The app's logic, with no drawing code. The old screens and the TypeScript interface both stand on it.

pub mod app;
pub mod characters;
pub mod chat;
pub mod dates;
pub mod explore;
/// The Git client's engine, for the interfaces.
pub use vivianne_git as git;
pub mod machines;
pub mod notify;
pub mod pairing;
pub mod panels;
pub mod saved;
pub mod services;
pub mod settings;
pub mod source;
pub mod suggest;
pub mod sync;
pub mod text;
pub mod theme;
pub mod tuning;
pub mod usage;
pub mod voice;
pub mod work;
pub mod worst;
