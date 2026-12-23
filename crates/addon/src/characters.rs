//! The mini characters.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use serde::Serialize;
use vivianne_host::characters;

use crate::chat::json;
use crate::job::Job;
use crate::providers::read;

#[allow(dead_code)]
#[derive(Serialize)]
struct Offered {
    names: &'static [&'static str],
    animations: &'static [&'static str],
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn characters_offered() -> Result<String> {
    json(&Offered {
        names: characters::NAMES,
        animations: characters::ANIMATIONS,
    })
}

#[allow(dead_code)]
/// The pictures of one loop: `{paths, ms}`. Drawn the first time, which takes a moment.
#[napi(ts_return_type = "Promise<string>")]
#[must_use]
pub fn character_frames(name: String, animation: String) -> AsyncTask<Job> {
    read(move || async move {
        // Both become parts of a folder's name, so only the listed ones are taken.
        if !characters::NAMES.contains(&name.as_str())
            || !characters::ANIMATIONS.contains(&animation.as_str())
        {
            return Err("There is no such character or animation.".to_owned());
        }
        tokio::task::spawn_blocking(move || characters::ensure(&name, &animation))
            .await
            .map_err(|e| e.to_string())?
    })
}
