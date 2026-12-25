//! The folder a job works in: `in/` holds what the person sent, and only plain files directly in `out/` go back.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use aws_lc_rs::digest;
use vivianne_projects::jobs::{MOST_FILE_BYTES, MOST_FILES};

use super::secrets::hex;

pub(super) fn sha256(bytes: &[u8]) -> String {
    hex(digest::digest(&digest::SHA256, bytes).as_ref())
}

/// `name` as a file name that stays in its folder on every system.
#[must_use]
pub(super) fn safe_name(name: &str) -> String {
    let kept: String = name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default()
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(120)
        .collect();
    let kept = kept.trim_matches(['.', ' ']).to_owned();
    let stem = kept.split('.').next().unwrap_or_default().to_uppercase();
    let taken = ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str())
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")));
    match kept.as_str() {
        "" => "file".to_owned(),
        _ if taken => format!("_{kept}"),
        _ => kept,
    }
}

/// A path in `folder` for `name` that nothing has yet.
#[must_use]
pub(super) fn free_path(folder: &Path, name: &str) -> PathBuf {
    let name = safe_name(name);
    let (stem, end) = match name.rsplit_once('.') {
        Some((stem, end)) if !stem.is_empty() => (stem.to_owned(), format!(".{end}")),
        _ => (name.clone(), String::new()),
    };
    let mut path = folder.join(&name);
    let mut n = 2;
    while path.symlink_metadata().is_ok() {
        path = folder.join(format!("{stem} ({n}){end}"));
        n += 1;
    }
    path
}

/// What the plain files in `out/` hold now, by name. Folders and links are not files.
fn plain_files(out: &Path) -> BTreeMap<String, PathBuf> {
    let Ok(all) = std::fs::read_dir(out) else {
        return BTreeMap::new();
    };
    all.flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect()
}

/// What was in `out/` before the job began, so that only what it made goes back.
pub(super) fn before(out: &Path) -> BTreeMap<String, String> {
    plain_files(out)
        .into_iter()
        .filter_map(|(name, path)| Some((name, sha256(&std::fs::read(path).ok()?))))
        .collect()
}

pub(super) struct Made {
    pub name: String,
    pub bytes: Vec<u8>,
    pub sha256: String,
}

/// The files the job made or changed, and the names of those too many or too large to send.
pub(super) fn made(out: &Path, before: &BTreeMap<String, String>) -> (Vec<Made>, Vec<String>) {
    let (mut files, mut left) = (Vec::new(), Vec::new());
    let mut room = MOST_FILE_BYTES;
    for (name, path) in plain_files(out) {
        let size = path.symlink_metadata().map_or(u64::MAX, |m| m.len());
        if size > room {
            left.push(name);
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            left.push(name);
            continue;
        };
        let sha256 = sha256(&bytes);
        if before.get(&name) == Some(&sha256) {
            continue;
        }
        if files.len() == MOST_FILES || bytes.len() as u64 > room {
            left.push(name);
            continue;
        }
        room -= bytes.len() as u64;
        files.push(Made {
            name,
            bytes,
            sha256,
        });
    }
    (files, left)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_the_phone_never_leaves_the_folder() {
        for (given, kept) in [
            ("../../etc/passwd", "passwd"),
            ("C:\\Windows\\win.ini", "win.ini"),
            ("a:b?.txt", "a_b_.txt"),
            ("..", "file"),
            ("", "file"),
            ("con.txt", "_con.txt"),
            (".env", "env"),
            ("résumé v2.pdf", "résumé v2.pdf"),
        ] {
            assert_eq!(safe_name(given), kept, "{given}");
        }
    }

    #[test]
    fn only_new_plain_files_go_back() {
        let out = std::env::temp_dir().join(format!("viv-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        std::fs::create_dir_all(out.join("folder")).unwrap();
        std::fs::write(out.join("old.txt"), "old").unwrap();
        std::fs::write(out.join("changed.txt"), "1").unwrap();
        let then = before(&out);
        std::fs::write(out.join("changed.txt"), "2").unwrap();
        std::fs::write(out.join("new.txt"), "new").unwrap();
        std::fs::write(out.join("folder/deep.txt"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", out.join("link")).unwrap();
        let (files, left) = made(&out, &then);
        let names: Vec<_> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["changed.txt", "new.txt"]);
        assert!(left.is_empty());
        assert_eq!(free_path(&out, "new.txt"), out.join("new (2).txt"));
        let _ = std::fs::remove_dir_all(out);
    }
}
