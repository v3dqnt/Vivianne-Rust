//! The banner at the top of the sidebar: the picture chosen for this workspace, or two colours made from its name.

use std::path::{Path, PathBuf};

use super::{App, AppUpdate};

/// What the app can draw.
const PICTURES: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];
pub const NOT_A_PICTURE: &str = "Choose a PNG, JPEG, WebP or GIF file.";

#[must_use]
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PICTURES.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

/// A hue from 0 to 1 that stays the same for a name, so each workspace without a picture has its own colour.
#[must_use]
pub fn hue(name: &str) -> f32 {
    let sum = name.bytes().fold(0_u32, |sum, byte| {
        sum.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    f32::from(u16::try_from(sum % 360).unwrap_or(0)) / 360.0
}

/// The picture saved for `workspace`, if it is still there.
#[must_use]
pub fn saved(workspace: &Path) -> Option<PathBuf> {
    crate::saved::ui_state::load()
        .banners
        .get(&workspace.display().to_string())
        .map(PathBuf::from)
        .filter(|picture| picture.is_file())
}

impl App {
    /// Keeps a picture's path as this project's banner, or takes the banner away. The file stays where it is.
    ///
    /// # Errors
    /// When the file is not a kind the app can draw.
    pub fn set_banner(&self, picture: Option<&Path>) -> Result<(), String> {
        if picture.is_some_and(|p| !is_picture(p)) {
            return Err(NOT_A_PICTURE.to_owned());
        }
        let picture = picture.map(|p| p.display().to_string());
        crate::saved::ui_state::save_banner(
            &self.workspace().display().to_string(),
            picture.as_deref(),
        );
        self.tell(AppUpdate::Lists);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_the_app_can_draw_are_pictures() {
        for yes in ["a.png", "b.JPG", "c.jpeg", "d.webp", "e.gif"] {
            assert!(is_picture(Path::new(yes)), "{yes}");
        }
        for no in ["a.exe", "b.svg", "c", "png", "d.png.txt"] {
            assert!(!is_picture(Path::new(no)), "{no}");
        }
    }

    #[test]
    fn a_workspaces_colour_stays_its_own() {
        assert_eq!(hue("Vivianne.rs").to_bits(), hue("Vivianne.rs").to_bits());
        assert!((0.0..1.0).contains(&hue("Vivianne.rs")));
        assert!((hue("alpha") - hue("beta")).abs() > f32::EPSILON);
    }
}
