//! A real shell in a project folder: the pseudo terminal, the screen as plain data, and key presses.

pub mod keys;
mod live;
pub mod screen;
pub mod session;

pub use live::{Run, Terminal, Update};
