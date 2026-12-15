//! The look: colours, size and typefaces.

use napi::Result;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use vivianne_host::theme::{self, fonts};

use crate::chat::json;

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn theme_look(system_dark: bool) -> Result<String> {
    json(&theme::look(system_dark))
}

#[allow(dead_code)]
/// The font files to register before drawing.
#[napi(catch_unwind)]
#[must_use]
pub fn font_files() -> Vec<Buffer> {
    fonts::files()
        .into_iter()
        .map(|bytes| bytes.into_owned().into())
        .collect()
}
