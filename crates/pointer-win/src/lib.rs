//! Windows: the mouse, the keyboard and the screen, behind `vivianne_pointer`'s `Driver`. The key tables and the app
//! list are pure and tested; the calls into Windows are in `win.rs`, the only place with `unsafe`.

pub mod apps;
#[cfg(windows)]
pub mod bar;
pub mod keys;
#[cfg(windows)]
pub mod win;
