//! The projects on this computer, sent to your profile on the service so they show there (each one private until
//! you switch it on, on the profile page). Only a project's random id, its name, its main language and its GitHub
//! link go: never a folder path, never a file, never a description (that is yours to write on the profile).
//! A sync only adds and updates, so another computer's projects stay.

use std::path::Path;

use serde_json::{Value, json};

use super::Explore;

/// What one project sends.
#[must_use]
pub fn entry(id: &str, name: &str, folder: &Path) -> Value {
    json!({
        "id": id,
        "name": name.chars().take(80).collect::<String>(),
        "language": language_of(folder),
        "github": github_of(folder),
    })
}

/// The language a folder's marker files say, without looking through the folder.
#[must_use]
pub fn language_of(folder: &Path) -> Option<&'static str> {
    const MARKERS: &[(&str, &str)] = &[
        ("Cargo.toml", "Rust"),
        ("tsconfig.json", "TypeScript"),
        ("package.json", "JavaScript"),
        ("pyproject.toml", "Python"),
        ("requirements.txt", "Python"),
        ("go.mod", "Go"),
        ("pom.xml", "Java"),
        ("build.gradle", "Java"),
        ("build.gradle.kts", "Kotlin"),
        ("Package.swift", "Swift"),
        ("Gemfile", "Ruby"),
        ("composer.json", "PHP"),
        ("pubspec.yaml", "Dart"),
        ("mix.exs", "Elixir"),
        ("CMakeLists.txt", "C++"),
    ];
    MARKERS
        .iter()
        .find(|(file, _)| folder.join(file).is_file())
        .map(|(_, language)| *language)
}

/// `https://github.com/<owner>/<repo>` from the folder's `origin`, read from its git config. Anything that is not
/// GitHub gives nothing, and a sign-in written into the address is never kept.
#[must_use]
pub fn github_of(folder: &Path) -> Option<String> {
    let config = std::fs::read_to_string(folder.join(".git").join("config")).ok()?;
    let mut in_origin = false;
    for line in config.lines().map(str::trim) {
        if line.starts_with('[') {
            in_origin = line == "[remote \"origin\"]";
        } else if in_origin
            && let Some(url) = line
                .strip_prefix("url")
                .map(str::trim_start)
                .and_then(|l| l.strip_prefix('='))
        {
            return github_link(url.trim());
        }
    }
    None
}

/// The plain link for a GitHub remote: `https://…`, `git@github.com:…` or `ssh://git@github.com/…`.
#[must_use]
pub fn github_link(remote: &str) -> Option<String> {
    let path = if let Some(rest) = remote.strip_prefix("git@github.com:") {
        rest
    } else {
        let rest = remote
            .strip_prefix("https://")
            .or_else(|| remote.strip_prefix("ssh://"))?;
        let (host, path) = rest.split_once('/')?;
        // Whatever sign-in is written before the host is left behind.
        let host = host.rsplit('@').next()?;
        if host != "github.com" {
            return None;
        }
        path
    };
    let path = path.trim_end_matches('/').trim_end_matches(".git");
    let (owner, repo) = path.split_once('/')?;
    let word = |w: &str| {
        !w.is_empty()
            && w.len() <= 100
            && w != ".."
            && w.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    };
    (word(owner) && word(repo)).then(|| format!("https://github.com/{owner}/{repo}"))
}

impl Explore {
    /// Sends this computer's projects to your profile, when you are signed in. Quiet when you are not, or the service
    /// can't be reached: the next one tries again.
    pub async fn sync_pc_projects(&self) {
        let Some((service, _)) = self.service().filter(|(s, _)| s.signed_in()) else {
            return;
        };
        let projects: Vec<Value> = vivianne_runtime::projects::list()
            .into_iter()
            .filter_map(|p| {
                let folder = p.path.as_deref().map(Path::new).filter(|f| f.is_dir())?;
                Some(entry(&p.id, &p.name, folder))
            })
            .take(vivianne_hub_client::MOST_PROFILE_PROJECTS)
            .collect();
        if projects.is_empty() {
            return;
        }
        let _ = service.sync_profile_projects(&projects).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_github_address_is_kept_and_never_a_sign_in_in_it() {
        assert_eq!(
            github_link("git@github.com:ada/engine.git").as_deref(),
            Some("https://github.com/ada/engine")
        );
        assert_eq!(
            github_link("https://x-access-token:ghs_secret@github.com/ada/engine.git").as_deref(),
            Some("https://github.com/ada/engine")
        );
        assert_eq!(
            github_link("ssh://git@github.com/ada/engine").as_deref(),
            Some("https://github.com/ada/engine")
        );
        assert_eq!(github_link("https://gitlab.com/ada/engine"), None);
        assert_eq!(
            github_link("https://github.com.evil.example/ada/engine"),
            None
        );
        assert_eq!(github_link("C:/repos/engine"), None);
    }

    #[test]
    fn what_a_project_sends_has_no_path_and_a_plain_link() {
        let folder = std::env::temp_dir().join(format!("viv-pc-projects-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(".git")).expect("a folder");
        std::fs::write(folder.join("Cargo.toml"), "").expect("a marker");
        std::fs::write(
            folder.join(".git").join("config"),
            "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://me:tok@github.com/ada/engine.git\n",
        )
        .expect("a config");
        let sent = entry("3f2c-id", "engine", &folder);
        let text = sent.to_string();
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(
            sent,
            json!({ "id": "3f2c-id", "name": "engine", "language": "Rust", "github": "https://github.com/ada/engine" })
        );
        assert!(
            !text.contains("viv-pc-projects") && !text.contains("tok"),
            "{text}"
        );
    }
}
