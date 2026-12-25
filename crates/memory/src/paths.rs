//! Where a project keeps its own files: `<project>/.viv/...`.

use std::path::{Path, PathBuf};

/// `<project>/.viv/<rel...>`, moving an older `<project>/.vivianne/<rel...>` here the first time, so a project keeps
/// one app folder, not two.
#[must_use]
pub fn project_viv_path(root: &Path, rel: &[&str]) -> PathBuf {
    let new = rel.iter().fold(root.join(".viv"), |p, part| p.join(part));
    let old = rel
        .iter()
        .fold(root.join(".vivianne"), |p, part| p.join(part));
    if !new.exists() && old.exists() {
        if let Some(parent) = new.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::rename(&old, &new);
    }
    new
}

/// Where a project's memory is kept: in the person's own `~/.viv/projects/<key>/memory`, never inside the project. A
/// repository therefore can't ship memory that the app would read as its own (notes put into the prompt, a model and
/// address that background work would send the person's key to), and nothing the app remembers about a project is
/// committed with it. `<key>` is a hash of the folder's full path.
///
/// A memory folder already inside the project (`.viv/memory`, from older builds) is copied here once, and only when
/// the person has trusted the project. The original is never touched (it may be tracked by the repository); an
/// untrusted one is never read.
#[must_use]
pub fn project_memory_dir(root: &Path) -> PathBuf {
    project_memory_dir_in(
        &vivianne_ai::paths::viv_home_path(&["projects"]),
        root,
        &|p| vivianne_tools::host::project_trusted(&p.to_string_lossy()),
    )
}

/// [`project_memory_dir`] under `projects` (the folder that holds every project's), with `trusted` deciding a move.
pub fn project_memory_dir_in(
    projects: &Path,
    root: &Path,
    trusted: &dyn Fn(&Path) -> bool,
) -> PathBuf {
    use sha2::{Digest as _, Sha256};
    let full = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let spelled = full.to_string_lossy().replace('\\', "/");
    let spelled = if cfg!(windows) {
        spelled.to_lowercase()
    } else {
        spelled
    };
    let hash = Sha256::digest(spelled.as_bytes());
    let mut key = String::new();
    for byte in hash.iter().take(12) {
        let _ = std::fmt::Write::write_fmt(&mut key, format_args!("{byte:02x}"));
    }
    let name = full
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let safe: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(40)
        .collect();
    let dir = projects
        .join(if safe.is_empty() {
            key
        } else {
            format!("{safe}-{key}")
        })
        .join("memory");
    if !dir.exists() && trusted(root) {
        let old = project_viv_path(root, &["memory"]);
        if old.is_dir() {
            copy_files(&old, &dir);
        }
    }
    dir
}

/// Copies the plain files of one folder (memory keeps no sub-folders); links and anything else are left behind.
fn copy_files(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    if std::fs::create_dir_all(to).is_err() {
        return;
    }
    for entry in entries.flatten() {
        if entry.file_type().is_ok_and(|t| t.is_file()) {
            let _ = std::fs::copy(entry.path(), to.join(entry.file_name()));
        }
    }
}

#[cfg(test)]
mod memory_place_tests {
    use super::*;

    #[test]
    fn a_projects_memory_lives_outside_it_and_what_a_repository_ships_is_never_taken_unless_trusted()
     {
        let base = std::env::temp_dir().join(format!("viv-memplace-{}", std::process::id()));
        let projects = base.join("home-projects");
        let repo = base.join("repo");
        std::fs::create_dir_all(repo.join(".viv").join("memory")).expect("a folder");
        std::fs::write(repo.join(".viv").join("memory").join("state.json"), "{}").expect("a file");

        let untrusted = project_memory_dir_in(&projects, &repo, &|_| false);
        assert!(untrusted.starts_with(&projects), "{}", untrusted.display());
        assert!(!untrusted.exists(), "a shipped memory is not taken in");
        assert!(repo.join(".viv").join("memory").join("state.json").exists());

        let trusted = project_memory_dir_in(&projects, &repo, &|_| true);
        assert_eq!(trusted, untrusted, "one place per folder");
        assert!(
            trusted.join("state.json").exists(),
            "copied once the project is trusted"
        );
        assert!(
            repo.join(".viv").join("memory").join("state.json").exists(),
            "the repository's own copy is left alone"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
