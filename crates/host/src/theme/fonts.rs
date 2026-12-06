//! The app's typefaces. General Sans is read from the person's own copy in `~/.viv/fonts/general-sans/`, since its
//! licence forbids passing the files on in a repository. Quicksand (SIL Open Font License 1.1, the licence beside the
//! files in `assets/fonts/`) is compiled in and fills in when there is no copy.

use std::borrow::Cow;
use std::path::Path;
use std::sync::LazyLock;

const COMPILED: [&[u8]; 5] = [
    include_bytes!("../../assets/fonts/Quicksand-Regular.otf"),
    include_bytes!("../../assets/fonts/Quicksand-Light.otf"),
    include_bytes!("../../assets/fonts/Quicksand-Medium.otf"),
    include_bytes!("../../assets/fonts/Quicksand-SemiBold.otf"),
    include_bytes!("../../assets/fonts/Quicksand-Bold.otf"),
];

/// The family compiled in.
pub const ALTERNATE_FAMILY: &str = "Quicksand";
/// The app's first typeface.
pub const FIRST_FAMILY: &str = "General Sans";

static OWN: LazyLock<Vec<Vec<u8>>> = LazyLock::new(|| {
    vivianne_ai::paths::viv_home()
        .ok()
        .map(|home| read(&home.join("fonts").join("general-sans")))
        .unwrap_or_default()
});

/// Every `.otf` and `.ttf` file in `folder`, the Regular weight first: GPUIX draws everything bold when another
/// weight of a family is registered before it.
fn read(folder: &Path) -> Vec<Vec<u8>> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("otf") || x.eq_ignore_ascii_case("ttf"))
        })
        .collect();
    files.sort_by_key(|p| {
        (
            !p.file_stem()
                .is_some_and(|s| s.to_string_lossy().ends_with("-Regular")),
            p.clone(),
        )
    });
    files
        .into_iter()
        .filter_map(|p| std::fs::read(p).ok())
        .collect()
}

fn family_for(own: &[Vec<u8>]) -> &'static str {
    if own.is_empty() {
        ALTERNATE_FAMILY
    } else {
        FIRST_FAMILY
    }
}

/// The family the app's text is set in.
#[must_use]
pub fn family() -> &'static str {
    family_for(&OWN)
}

/// The font files to register at start: the compiled ones, then the person's own.
#[must_use]
pub fn files() -> Vec<Cow<'static, [u8]>> {
    COMPILED
        .iter()
        .map(|b| Cow::Borrowed(*b))
        .chain(OWN.iter().map(|b| Cow::Owned(b.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_compiled_typeface_is_five_fonts_of_one_family_and_the_persons_own_comes_first() {
        for bytes in COMPILED {
            // An OpenType file starts with its tag, and names its family in the name table (as UTF-16).
            assert_eq!(&bytes[..4], b"OTTO");
            let family: Vec<u8> = ALTERNATE_FAMILY
                .encode_utf16()
                .flat_map(u16::to_be_bytes)
                .collect();
            assert!(bytes.windows(family.len()).any(|w| w == family.as_slice()));
        }
        assert_eq!(family_for(&[]), "Quicksand");
        assert_eq!(family_for(&[vec![0]]), "General Sans");
    }

    #[test]
    fn only_font_files_are_read_and_the_regular_weight_comes_first() {
        let folder = std::env::temp_dir().join(format!("viv-fonts-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("A-Bold.OTF"), b"bold").unwrap();
        std::fs::write(folder.join("A-Regular.otf"), b"regular").unwrap();
        std::fs::write(folder.join("licence.txt"), b"y").unwrap();
        assert_eq!(read(&folder), [b"regular".to_vec(), b"bold".to_vec()]);
        assert!(read(&folder.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(folder);
    }
}
