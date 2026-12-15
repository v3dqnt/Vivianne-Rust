//! Part of `collab.rs`.

use super::{Path, first_line};

// ── Git ───────────────────────────────────────────────────────────────────────────────────────────────────────

use vivianne_tools::git::git as run_git;

pub(super) async fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    run_git(&dir.display().to_string(), args).await
}

/// The partner's fetched commit, if there is one.
pub async fn partner_tip(dir: &Path) -> Option<String> {
    git(dir, &["rev-parse", "refs/viv/partner"])
        .await
        .ok()
        .map(|t| t.trim().to_owned())
}

/// The folder's HEAD.
pub async fn head(dir: &Path) -> Option<String> {
    git(dir, &["rev-parse", "HEAD"]).await.ok()
}

/// Commits everything in the folder, as `author` when git has no identity set. `None` when there was nothing to
/// commit or the folder is not a repository. Returns the short hash.
///
/// # Errors
/// Git refused.
pub async fn commit_all(dir: &Path, author: &str, message: &str) -> Result<Option<String>, String> {
    if !dir.join(".git").exists() {
        return Ok(None);
    }
    git(dir, &["add", "-A"]).await?;
    if git(dir, &["diff", "--cached", "--quiet"]).await.is_ok() {
        return Ok(None);
    }
    let has_identity = git(dir, &["config", "user.email"])
        .await
        .is_ok_and(|e| !e.is_empty());
    let name = format!("user.name={author}");
    let mut args: Vec<&str> = Vec::new();
    if !has_identity {
        args.extend(["-c", name.as_str(), "-c", "user.email=vivianne@localhost"]);
    }
    args.extend(["commit", "--no-verify", "-q", "-m", message]);
    git(dir, &args).await?;
    Ok(git(dir, &["rev-parse", "--short", "HEAD"]).await.ok())
}

/// What a bundle carries: the base it starts after, the tip it ends at, and the bytes.
#[allow(missing_debug_implementations)]
pub struct Bundle {
    pub base: Option<String>,
    pub head: String,
    pub bytes: Vec<u8>,
}

/// The commits the partner lacks, as a git bundle. `None` when they are up to date.
///
/// # Errors
/// Git could not make the bundle.
pub async fn bundle_since(dir: &Path, base: Option<&str>) -> Result<Option<Bundle>, String> {
    let Some(tip) = head(dir).await else {
        return Ok(None);
    };
    if base == Some(tip.as_str()) {
        return Ok(None);
    }
    // A base we do not have (or none yet) means sending the whole history.
    let base = match base {
        Some(b)
            if git(dir, &["cat-file", "-e", &format!("{b}^{{commit}}")])
                .await
                .is_ok() =>
        {
            Some(b.to_owned())
        }
        _ => None,
    };
    let file = std::env::temp_dir().join(format!("viv-bundle-{}.bundle", uuid::Uuid::new_v4()));
    let range = base
        .as_ref()
        .map_or_else(|| "HEAD".to_owned(), |b| format!("{b}..HEAD"));
    let made = git(
        dir,
        &[
            "bundle",
            "create",
            "-q",
            &file.display().to_string(),
            &range,
        ],
    )
    .await;
    let bytes = std::fs::read(&file).unwrap_or_default();
    let _ = std::fs::remove_file(&file);
    match made {
        Err(e) if e.contains("empty bundle") => Ok(None),
        Err(e) => Err(e),
        Ok(_) => Ok(Some(Bundle {
            base,
            head: tip,
            bytes,
        })),
    }
}

/// Fetches a partner's bundle into `refs/viv/partner`, ready to merge.
///
/// # Errors
/// The bundle is not one, or does not fit this repository.
pub async fn fetch_bundle(dir: &Path, bytes: &[u8]) -> Result<(), String> {
    let file = std::env::temp_dir().join(format!("viv-incoming-{}.bundle", uuid::Uuid::new_v4()));
    std::fs::write(&file, bytes)
        .map_err(|e| format!("couldn't save the partner's commits: {e}"))?;
    let result = git(
        dir,
        &[
            "fetch",
            "-q",
            &file.display().to_string(),
            "+HEAD:refs/viv/partner",
        ],
    )
    .await;
    let _ = std::fs::remove_file(&file);
    result.map(|_| ())
}

/// Whether a changed path is one that runs code when the project is built, tested, opened or entered: a build script,
/// a package manifest's scripts, tool and editor config, CI. A partner who changed one could run anything on this
/// machine the next time the agent builds.
#[must_use]
pub fn runs_code(path: &str) -> bool {
    let path = path.replace('\\', "/");
    let name = path.rsplit('/').next().unwrap_or(&path);
    let dirs = [
        ".cargo/",
        ".vscode/",
        ".viv/",
        ".github/",
        ".husky/",
        ".devcontainer/",
        ".idea/",
        ".gitlab-ci",
        ".circleci/",
    ];
    let names = [
        "build.rs",
        "Cargo.toml",
        "rust-toolchain",
        "rust-toolchain.toml",
        "package.json",
        ".npmrc",
        ".yarnrc",
        ".yarnrc.yml",
        "bunfig.toml",
        "Makefile",
        "makefile",
        "GNUmakefile",
        "CMakeLists.txt",
        "setup.py",
        "setup.cfg",
        "pyproject.toml",
        "conftest.py",
        "tox.ini",
        "noxfile.py",
        ".envrc",
        ".env",
        "Dockerfile",
        "docker-compose.yml",
        "justfile",
        "Justfile",
        "Rakefile",
        "Gemfile",
        "build.gradle",
        "build.gradle.kts",
        "settings.gradle",
        "pom.xml",
        "go.mod",
        ".gitattributes",
        ".gitmodules",
        ".pre-commit-config.yaml",
        ".lefthookrc",
        "lefthook.yml",
        "AGENTS.md",
        "CLAUDE.md",
        ".tool-versions",
        ".mise.toml",
        "flake.nix",
        "shell.nix",
    ];
    let configs = [
        ".config.js",
        ".config.ts",
        ".config.mjs",
        ".config.cjs",
        ".sh",
        ".ps1",
        ".bat",
        ".cmd",
    ];
    dirs.iter()
        .any(|d| path.starts_with(d) || path.contains(&format!("/{d}")))
        || names.contains(&name)
        || configs.iter().any(|c| name.ends_with(c))
}

/// The partner's changes, against this folder's HEAD, that need the person to look first: files that run code (see
/// [`runs_code`]) and symbolic links (which can point anywhere on this machine).
///
/// # Errors
/// Git refused.
pub async fn needs_review(dir: &Path) -> Result<Vec<String>, String> {
    let raw = git(
        dir,
        &["diff", "--raw", "--no-renames", "HEAD...refs/viv/partner"],
    )
    .await?;
    Ok(raw
        .lines()
        .filter_map(|line| {
            let (meta, path) = line.split_once('\t')?;
            let new_mode = meta.split_whitespace().nth(1).unwrap_or("");
            (new_mode == "120000" || runs_code(path)).then(|| path.to_owned())
        })
        .collect())
}

/// Merges the partner's fetched commits. Local work is committed first, so the merge never has to touch
/// uncommitted changes. A conflict aborts the merge and says where. Commits that change files which run code, or add
/// links, wait until the person allows that exact commit (`approved`).
///
/// # Errors
/// What went wrong, for the user and the agent.
pub async fn merge_partner(dir: &Path, author: &str, approved: Option<&str>) -> Result<(), String> {
    let partner = git(dir, &["rev-parse", "refs/viv/partner"])
        .await?
        .trim()
        .to_owned();
    if approved != Some(partner.as_str()) {
        let held = needs_review(dir).await?;
        if !held.is_empty() {
            // HELD marks this error for the caller.
            let shown: Vec<&str> = held.iter().take(8).map(String::as_str).collect();
            return Err(format!(
                "Your partner's latest changes touch files that run code ({}{}), so they were not merged. Look at them (`git diff HEAD...refs/viv/partner`) and allow them in the pairing panel, or merge them yourself.",
                shown.join(", "),
                if held.len() > shown.len() {
                    ", …"
                } else {
                    ""
                }
            ));
        }
    }
    let _ = commit_all(
        dir,
        author,
        &format!("{author}: work in progress (saved before merging the partner's changes)"),
    )
    .await;
    match git(dir, &["merge", "--no-edit", "-q", "refs/viv/partner"]).await {
        Ok(_) => Ok(()),
        Err(e) => {
            let conflicts = git(dir, &["diff", "--name-only", "--diff-filter=U"])
                .await
                .unwrap_or_default();
            let _ = git(dir, &["merge", "--abort"]).await;
            Err(if conflicts.is_empty() {
                format!(
                    "Couldn't merge your partner's latest changes: {}",
                    first_line(&e, 200)
                )
            } else {
                format!(
                    "Your partner's latest changes conflict with yours in {}: the merge was aborted and nothing was changed. Resolve by hand (their commits are at refs/viv/partner).",
                    conflicts.lines().collect::<Vec<_>>().join(", ")
                )
            })
        }
    }
}

/// Pulls (rebasing) and pushes the shared remote.
pub async fn sync_remote(dir: &Path) -> Result<(), String> {
    git(dir, &["pull", "--rebase", "--autostash", "-q", "origin"]).await?;
    git(dir, &["push", "-q", "origin", "HEAD"])
        .await
        .map(|_| ())
}

#[must_use]
pub fn first_line_of(text: &str, max: usize) -> String {
    first_line(text, max)
}
