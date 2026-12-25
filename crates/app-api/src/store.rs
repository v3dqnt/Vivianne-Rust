//! Where an app keeps its own files. They live under Vivianne's home, in a folder named for the app, never in a
//! project: `<home>/apps/<app>/data/` for what belongs to the app, and `<home>/apps/<app>/projects/<key>/` for what
//! belongs to one project. The key is the project's folder name and a short hash of its full path, so two projects
//! with one name do not share a store.

use std::path::{Path, PathBuf};

use crate::grants::{hash_token, id_ok};

/// The folder for what belongs to the app as a whole.
pub fn app_dir(home: &Path, app: &str) -> Result<PathBuf, String> {
    let dir = base(home, app)?.join("data");
    make(dir)
}

/// The folder for what belongs to one project. `project` is the folder as the person approved it.
pub fn project_dir(home: &Path, app: &str, project: &Path) -> Result<PathBuf, String> {
    let name: String = project
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .take(32)
        .collect();
    let hash = hash_token(&project.display().to_string().to_lowercase());
    let key = format!("{}-{}", name.trim_matches('-'), &hash[..12]);
    make(base(home, app)?.join("projects").join(key))
}

fn base(home: &Path, app: &str) -> Result<PathBuf, String> {
    if !id_ok(app) {
        return Err("bad app id".to_owned());
    }
    Ok(home.join("apps").join(app))
}

fn make(dir: PathBuf) -> Result<PathBuf, String> {
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_are_per_app_and_per_project_and_never_inside_a_project() {
        let h = std::env::temp_dir().join(format!("viv-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        let a = project_dir(&h, "kit", Path::new("C:/work/site")).unwrap();
        let b = project_dir(&h, "kit", Path::new("D:/other/site")).unwrap();
        assert_ne!(a, b, "one name, two places");
        assert!(a.starts_with(h.join("apps").join("kit").join("projects")));
        assert_eq!(
            a,
            project_dir(&h, "kit", Path::new("C:/work/site")).unwrap()
        );
        assert!(app_dir(&h, "kit").unwrap().ends_with("data"));
        assert!(app_dir(&h, "../x").is_err());
        let _ = std::fs::remove_dir_all(&h);
    }
}
