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

/// Folders that hold what was fetched or built to do the work, not what it was for.
const SCRATCH: [&str; 6] = [
    "node_modules",
    "__pycache__",
    "venv",
    "target",
    "vendor",
    "site-packages",
];
/// The most files looked at in a folder, and the most bytes read to put them in one archive.
const MOST_LOOKED: usize = 2000;
const MOST_ZIPPED: u64 = 200 * 1024 * 1024;

/// The plain files in `dir`, by name. In a folder of work apart: in its folders too, save what was attached and what is scratch. Links are
/// not followed.
fn plain_files(dir: &Path) -> BTreeMap<String, PathBuf> {
    let whole = crate::superbot::is_job(dir);
    let mut found = BTreeMap::new();
    let mut left = vec![(dir.to_path_buf(), String::new())];
    while let Some((at, under)) = left.pop() {
        let Ok(all) = std::fs::read_dir(at) else {
            continue;
        };
        for entry in all.flatten() {
            let (Ok(kind), name) = (entry.file_type(), entry.file_name()) else {
                continue;
            };
            let name = name.to_string_lossy().into_owned();
            let scratch = name.starts_with('.')
                || std::path::Path::new(&name)
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("tmp"));
            if whole && scratch {
                continue;
            }
            let full = format!("{under}{name}");
            if kind.is_file() && found.len() < MOST_LOOKED {
                found.insert(full, entry.path());
            } else if kind.is_dir() && whole && !SCRATCH.contains(&name.as_str()) {
                left.push((entry.path(), format!("{full}/")));
            }
        }
    }
    found
}

/// What tells a file from how it was: its contents, or for one too large to send, its size and time.
fn mark(path: &Path) -> Option<String> {
    let meta = path.symlink_metadata().ok()?;
    if meta.len() > MOST_FILE_BYTES {
        return Some(format!("{} {:?}", meta.len(), meta.modified().ok()));
    }
    Some(sha256(&std::fs::read(path).ok()?))
}

/// What was there before the job began, so that only what it made goes back.
pub(super) fn before(dir: &Path) -> BTreeMap<String, String> {
    plain_files(dir)
        .into_iter()
        .filter_map(|(name, path)| Some((name, mark(&path)?)))
        .collect()
}

pub(super) struct Made {
    pub name: String,
    pub bytes: Vec<u8>,
    pub sha256: String,
}

fn of(name: String, bytes: Vec<u8>) -> Made {
    let sha256 = sha256(&bytes);
    Made {
        name,
        bytes,
        sha256,
    }
}

/// One archive of `files`, when it is small enough to send.
fn zipped(files: &[(String, PathBuf, u64)]) -> Option<Made> {
    use std::io::Write as _;
    if files.iter().map(|f| f.2).sum::<u64>() > MOST_ZIPPED {
        return None;
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, path, _) in files {
        zip.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .ok()?;
        zip.write_all(&std::fs::read(path).ok()?).ok()?;
    }
    let bytes = zip.finish().ok()?.into_inner();
    (bytes.len() as u64 <= MOST_FILE_BYTES).then(|| of("files.zip".to_owned(), bytes))
}

/// The files the job made or changed, and the names of those too many or too large to send. In work apart,
/// what does not fit one by one goes as one archive when that does.
pub(super) fn made(dir: &Path, before: &BTreeMap<String, String>) -> (Vec<Made>, Vec<String>) {
    let whole = crate::superbot::is_job(dir);
    let (mut changed, mut left) = (Vec::new(), Vec::new());
    let found = plain_files(dir);
    if found.len() == MOST_LOOKED {
        left.push("files past the first 2000 in the folder".to_owned());
    }
    for (name, path) in found {
        let size = path.symlink_metadata().map_or(u64::MAX, |m| m.len());
        let same = before
            .get(&name)
            .is_some_and(|had| mark(&path).as_ref() == Some(had));
        if !same {
            changed.push((name, path, size));
        }
    }
    let all: u64 = changed.iter().fold(0, |sum, f| sum.saturating_add(f.2));
    if whole
        && (changed.len() > MOST_FILES || all > MOST_FILE_BYTES)
        && let Some(archive) = zipped(&changed)
    {
        return (vec![archive], left);
    }
    let (mut files, mut room) = (Vec::new(), MOST_FILE_BYTES);
    for (name, path, size) in changed {
        let fits = files.len() < MOST_FILES && size <= room;
        match fits.then(|| std::fs::read(&path).ok()).flatten() {
            Some(bytes) if bytes.len() as u64 <= room => {
                room -= bytes.len() as u64;
                files.push(of(name, bytes));
            }
            _ => left.push(name),
        }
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
