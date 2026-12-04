//! The mini characters (Kenney, CC0) that stand for agents. Each is a skinned 3D model with animations; `render`
//! draws it in software, and the pictures of one loop of an animation are kept as PNG files under
//! `~/.viv/characters/` so a character is drawn once. An interface plays the pictures.

mod render;

use std::path::PathBuf;

use serde::Serialize;

/// Bump when the drawing changes, so old pictures are not reused.
const VERSION: u32 = 1;
const COLORMAP: &[u8] = include_bytes!("../../assets/characters/colormap.png");
/// Pictures are this many pixels square.
const SIZE: usize = 192;
const FPS: f32 = 12.0;

macro_rules! characters {
    ($($name:literal),* $(,)?) => {
        /// Every character, by name.
        pub const NAMES: &[&str] = &[$($name),*];
        fn model_bytes(name: &str) -> Option<&'static [u8]> {
            match name {
                $($name => Some(include_bytes!(concat!("../../assets/characters/character-", $name, ".glb")) as &[u8]),)*
                _ => None,
            }
        }
    };
}

characters!(
    "male-a", "male-b", "male-c", "male-d", "male-e", "male-f", "male-g", "female-a", "female-b",
    "female-c", "female-d", "female-e", "female-f", "alien", "knight", "raider", "robot",
    "soldier", "worker", "zombie",
);

/// The animations worth offering for an agent, by the model's own names.
pub const ANIMATIONS: &[&str] = &[
    "idle",
    "walk",
    "sprint",
    "jump",
    "emote-yes",
    "emote-no",
    "pick-up",
    "interact-right",
    "sit",
    "crouch",
    "attack-melee-right",
    "die",
];

/// One loop, drawn: its pictures and how long each shows.
#[derive(Debug, Clone, Serialize)]
pub struct Frames {
    pub paths: Vec<PathBuf>,
    pub ms: u64,
}

fn folder(name: &str, animation: &str) -> PathBuf {
    vivianne_ai::paths::viv_home_path(&["characters", &format!("v{VERSION}"), name, animation])
}

/// The pictures of `animation` for `name`, drawing them first if they are not kept yet. Slow the first time.
///
/// # Errors
/// There is no such character, its model cannot be read, or a picture cannot be saved.
pub fn ensure(name: &str, animation: &str) -> Result<Frames, String> {
    let dir = folder(name, animation);
    let meta = dir.join("meta.json");
    if let Some(done) = std::fs::read_to_string(&meta)
        .ok()
        .and_then(|t| serde_json::from_str::<(usize, u64)>(&t).ok())
        && (0..done.0).all(|i| dir.join(format!("{i}.png")).is_file())
    {
        return Ok(Frames {
            paths: (0..done.0).map(|i| dir.join(format!("{i}.png"))).collect(),
            ms: done.1,
        });
    }
    let bytes = model_bytes(name).ok_or_else(|| format!("no character called {name}"))?;
    let model = render::Model::load(bytes, COLORMAP)?;
    let seconds = model.duration(animation);
    let count = ((seconds * FPS).round() as usize).clamp(1, 48);
    let pictures = model.render_loop(animation, count, SIZE);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut paths = Vec::with_capacity(count);
    for (i, rgba) in pictures.into_iter().enumerate() {
        let path = dir.join(format!("{i}.png"));
        image::save_buffer(
            &path,
            &rgba,
            SIZE as u32,
            SIZE as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
        paths.push(path);
    }
    let ms = if seconds > 0.0 {
        (seconds * 1000.0 / count as f32) as u64
    } else {
        1000
    };
    let _ = std::fs::write(
        &meta,
        serde_json::to_string(&(count, ms)).unwrap_or_default(),
    );
    Ok(Frames { paths, ms })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_draws_something_in_every_listed_animation() {
        for name in NAMES {
            let model =
                render::Model::load(model_bytes(name).expect("model"), COLORMAP).expect("loads");
            let names = model.animation_names();
            for animation in ANIMATIONS {
                assert!(
                    names.iter().any(|n| n == animation),
                    "{name} lacks {animation}"
                );
            }
            let frame = &model.render_loop("idle", 2, 64)[0];
            assert!(frame.chunks(4).any(|p| p[3] > 0), "{name} drew nothing");
        }
    }

    #[test]
    fn a_picture_for_looking_at() {
        let model =
            render::Model::load(model_bytes("male-a").expect("model"), COLORMAP).expect("loads");
        for (i, anim) in ["idle", "walk"].iter().enumerate() {
            let frames = model.render_loop(anim, 4, 192);
            image::save_buffer(
                std::env::temp_dir().join(format!("viv-char-{i}.png")),
                &frames[1],
                192,
                192,
                image::ColorType::Rgba8,
            )
            .expect("saves");
        }
    }
}
