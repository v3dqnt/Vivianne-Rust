//! Seeing the screen and acting on it by position: the steps a model may ask for, the checks on them, and what each
//! could cost. A port of the design of Opensky (MIT, Copyright (c) 2026 Saad Kamal and Opensky contributors); no
//! code is copied. Everything here is pure: the screen, the model and the input devices come later.

pub mod bar;
pub mod chord;
pub mod cost;
pub mod exec;
pub mod frame;
pub mod guard;
pub mod local;
pub mod screen;
pub mod step;
pub mod vision;
pub mod watch;
