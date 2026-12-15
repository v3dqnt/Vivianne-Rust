//! The person's profile: a name, a bio, a photo and a banner. Signed in, the name and bio are also kept in the account
//! (the app asks for that with the `pushProfile` explore command).

use std::path::PathBuf;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::saved::picture;
use vivianne_host::saved::profile::{self, Kind};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::settings::change;

#[allow(dead_code)]
fn kind(which: &str) -> std::result::Result<Kind, String> {
    match which {
        "avatar" => Ok(Kind::Avatar),
        "banner" => Ok(Kind::Banner),
        other => Err(format!("There is no picture called {other}.")),
    }
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn profile_page() -> Result<String> {
    let shown = profile::current();
    let initials = profile::initials(&shown.name);
    json(
        &serde_json::json!({ "name": shown.name, "initials": initials, "bio": shown.bio, "avatar": shown.avatar, "banner": shown.banner }),
    )
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_profile_name(name: String) -> Result<()> {
    profile::set_name(&name).map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn set_profile_bio(bio: String) -> Result<()> {
    profile::set_bio(&bio).map_err(failed)
}

#[allow(dead_code)]
#[napi(catch_unwind)]
pub fn clear_profile_pictures() -> Result<()> {
    profile::clear_pictures().map_err(failed)
}

#[allow(clippy::needless_pass_by_value, dead_code)]
/// The picture's size and the shape asked for, once it is one that can be used.
#[napi(catch_unwind)]
pub fn check_picture(which: String, path: String) -> Result<String> {
    let shape = picture::Shape::of(kind(&which).map_err(failed)?);
    let (width, height) = picture::size(&PathBuf::from(path)).map_err(failed)?;
    json(&serde_json::json!({ "width": width, "height": height, "shape": shape }))
}

#[allow(dead_code)]
/// Keeps the part of the picture under the frame: `zoom` times smaller than the biggest that fits, centred on
/// `(x, y)` in the picture's pixels.
#[napi(catch_unwind, ts_return_type = "Promise<string>")]
pub fn keep_picture(which: String, path: String, zoom: f64, x: f64, y: f64) -> AsyncTask<Job> {
    change(move || async move {
        let kind = kind(&which)?;
        tokio::task::spawn_blocking(move || {
            let path = PathBuf::from(path);
            let (width, height) = picture::size(&path)?;
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            let frame = picture::frame(
                (width as f32, height as f32),
                picture::Shape::of(kind).aspect,
                zoom as f32,
                x as f32,
                y as f32,
            );
            picture::keep(kind, &path, frame)
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
    })
}
