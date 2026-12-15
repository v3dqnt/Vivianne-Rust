//! What a project page reads from its linked repository on github.com: who committed, and the releases. Only public
//! data, read with the operator's token when the host gives one (`HUB_GITHUB_TOKEN`; without it GitHub allows 60
//! calls an hour per address). Every answer is checked by `vivianne_projects::page` before it is kept or shown; a
//! refusal (a private repository, a limit) is an empty list to the page, never an error.

use std::time::Duration;

use serde_json::Value;
use vivianne_projects::page::{
    Contributor, MAX_CONTRIBUTORS, MAX_RELEASE_NOTES, MAX_RELEASES, Release, plain_day,
    plain_github_avatar, plain_login, plain_release_link, plain_text,
};
use vivianne_projects::repository;
use vivianne_projects::review::{MARKER, RepoFacts, plain_sha};

const API: &str = "https://api.github.com";
const RAW: &str = "https://raw.githubusercontent.com";
/// A repository's whole file list can be long.
const MAX_TREE: usize = 8 * 1024 * 1024;
/// The marker and `package.json` are small; a larger one is not read.
const MAX_FILE: usize = 256 * 1024;
const TIMEOUT: Duration = Duration::from_secs(8);
const MAX_REPLY: usize = 1024 * 1024;

#[derive(Clone)]
pub struct Github {
    client: reqwest::Client,
    token: Option<String>,
}

impl std::fmt::Debug for Github {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Github")
            .field("token", &self.token.is_some())
            .finish_non_exhaustive()
    }
}

impl Github {
    /// # Errors
    /// The HTTP client could not be made.
    pub fn new(token: Option<&str>) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("vivianne-hub")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            client,
            token: token
                .map(str::trim)
                .filter(|t| !t.is_empty())
                .map(str::to_owned),
        })
    }

    /// The status and body of `url`, at most `most` bytes of it.
    async fn fetch(&self, url: &str, api: bool, most: usize) -> Result<(u16, Vec<u8>), String> {
        let mut request = self.client.get(url);
        if api {
            request = request.header("accept", "application/vnd.github+json");
            if let Some(token) = &self.token {
                request = request.header("authorization", format!("Bearer {token}"));
            }
        }
        let mut reply = request
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?;
        let status = reply.status().as_u16();
        let mut bytes = Vec::new();
        while let Some(chunk) = reply
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len() + chunk.len() > most {
                return Err("GitHub's answer was too large".to_owned());
            }
            bytes.extend_from_slice(&chunk);
        }
        Ok((status, bytes))
    }

    async fn get(&self, repo: &str, what: &str) -> Result<Value, String> {
        // Only a name `repository::parse` gives back unchanged goes into the address.
        if repository::parse(repo).as_deref() != Some(repo) {
            return Err("not a repository name".to_owned());
        }
        let (status, bytes) = self
            .fetch(&format!("{API}/repos/{repo}/{what}"), true, MAX_REPLY)
            .await?;
        if !(200..300).contains(&status) {
            return Err(format!("GitHub answered {status}"));
        }
        serde_json::from_slice(&bytes).map_err(|_| "GitHub's answer is not understood".to_owned())
    }

    /// What the check before listing needs of `repo` at commit `sha`: whether the commit is there, every file, the
    /// `.vivianne` marker, and the install scripts of a `package.json` at the root.
    ///
    /// # Errors
    /// GitHub did not answer, refused for another reason than a missing commit, or said something not understood.
    pub async fn facts(&self, repo: &str, sha: &str) -> Result<RepoFacts, String> {
        // Empty: the default branch, as it is now.
        let sha = if sha.is_empty() {
            let head = self.get(repo, "commits/HEAD").await?;
            head["sha"].as_str().unwrap_or_default().to_owned()
        } else {
            sha.to_owned()
        };
        let sha = sha.as_str();
        if repository::parse(repo).as_deref() != Some(repo) || !plain_sha(sha) {
            return Err("not a repository and commit".to_owned());
        }
        let (status, bytes) = self
            .fetch(
                &format!("{API}/repos/{repo}/git/trees/{sha}?recursive=1"),
                true,
                MAX_TREE,
            )
            .await?;
        if matches!(status, 404 | 409 | 422) {
            return Ok(RepoFacts {
                sha: sha.to_owned(),
                ..RepoFacts::default()
            });
        }
        if !(200..300).contains(&status) {
            return Err(format!("GitHub answered {status}"));
        }
        let tree: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "GitHub's answer is not understood".to_owned())?;
        let mut facts = files_of(&tree);
        facts.commit = true;
        sha.clone_into(&mut facts.sha);
        let has = |name: &str| facts.files.iter().any(|(path, _)| path == name);
        if has(MARKER) {
            facts.marker = self.raw(repo, sha, MARKER).await?;
        }
        if has("package.json")
            && let Some(text) = self.raw(repo, sha, "package.json").await?
        {
            facts.install_scripts = install_scripts(&text);
        }
        Ok(facts)
    }

    /// A file's text at `sha`, or `None` when there is none or it is too large.
    async fn raw(&self, repo: &str, sha: &str, path: &str) -> Result<Option<String>, String> {
        match self
            .fetch(&format!("{RAW}/{repo}/{sha}/{path}"), false, MAX_FILE)
            .await
        {
            Ok((200, bytes)) => Ok(String::from_utf8(bytes).ok()),
            Ok((404, _)) | Err(_) => Ok(None),
            Ok((status, _)) => Err(format!("GitHub answered {status} for a file")),
        }
    }

    /// The busiest committers of `repo` (`owner/name`), bots left out.
    ///
    /// # Errors
    /// GitHub did not answer, refused, or said something not understood.
    pub async fn contributors(&self, repo: &str) -> Result<Vec<Contributor>, String> {
        let said = self
            .get(repo, &format!("contributors?per_page={MAX_CONTRIBUTORS}"))
            .await?;
        Ok(contributors_of(&said))
    }

    /// The newest releases of `repo`, drafts left out.
    ///
    /// # Errors
    /// As [`Self::contributors`].
    pub async fn releases(&self, repo: &str) -> Result<Vec<Release>, String> {
        let said = self
            .get(repo, &format!("releases?per_page={MAX_RELEASES}"))
            .await?;
        Ok(releases_of(repo, &said))
    }
}

/// The files in a tree GitHub listed, and whether it left some out.
fn files_of(tree: &Value) -> RepoFacts {
    let files = tree["tree"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|entry| entry["type"] == "blob")
        .filter_map(|entry| {
            Some((
                entry["path"].as_str()?.to_owned(),
                entry["size"].as_u64().unwrap_or(0),
            ))
        })
        .collect();
    RepoFacts {
        files,
        truncated: tree["truncated"].as_bool().unwrap_or(false),
        ..RepoFacts::default()
    }
}

/// The scripts npm runs on install, from a `package.json`'s text.
fn install_scripts(text: &str) -> Vec<(String, String)> {
    let Ok(package) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    [
        "preinstall",
        "install",
        "postinstall",
        "prepare",
        "prepublish",
    ]
    .into_iter()
    .filter_map(|name| {
        Some((
            name.to_owned(),
            package["scripts"][name].as_str()?.to_owned(),
        ))
    })
    .collect()
}

fn contributors_of(said: &Value) -> Vec<Contributor> {
    said.as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["type"].as_str() != Some("Bot"))
        .filter_map(|c| {
            let login = c["login"].as_str().filter(|l| plain_login(l))?;
            Some(Contributor {
                login: login.to_owned(),
                avatar: c["avatar_url"].as_str().and_then(plain_github_avatar),
                commits: u32::try_from(c["contributions"].as_u64().unwrap_or(0))
                    .unwrap_or(u32::MAX),
            })
        })
        .take(MAX_CONTRIBUTORS)
        .collect()
}

fn releases_of(repo: &str, said: &Value) -> Vec<Release> {
    said.as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["draft"].as_bool() != Some(true))
        .filter_map(|r| {
            let tag = plain_text(r["tag_name"].as_str()?, 100).replace('\n', " ");
            let day = r["published_at"].as_str()?.get(..10)?;
            if tag.trim().is_empty() || !plain_day(day) {
                return None;
            }
            Some(Release {
                tag,
                name: plain_text(r["name"].as_str().unwrap_or_default(), 200).replace('\n', " "),
                published_on: day.to_owned(),
                notes: plain_text(r["body"].as_str().unwrap_or_default(), MAX_RELEASE_NOTES),
                url: plain_release_link(repo, r["html_url"].as_str()?)?,
            })
        })
        .take(MAX_RELEASES)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn contributors_are_checked_and_bots_left_out() {
        let said = json!([
            { "login": "ann", "avatar_url": "https://avatars.githubusercontent.com/u/1", "contributions": 40, "type": "User" },
            { "login": "dependabot[bot]", "contributions": 9, "type": "Bot" },
            { "login": "bad login", "contributions": 3, "type": "User" },
            { "login": "bob", "avatar_url": "https://evil.com/x.png", "contributions": 2, "type": "User" }
        ]);
        let found = contributors_of(&said);
        assert_eq!(found.len(), 2);
        assert_eq!(
            found[0].avatar.as_deref(),
            Some("https://avatars.githubusercontent.com/u/1")
        );
        assert_eq!(found[1].avatar, None);
        assert!(contributors_of(&json!({ "message": "Not Found" })).is_empty());
    }

    #[test]
    fn releases_are_checked_and_drafts_left_out() {
        let said = json!([
            { "tag_name": "v1.1", "name": "One one", "published_at": "2026-12-01T10:00:00Z", "body": "Fixed\r\nit",
              "html_url": "https://github.com/a/b/releases/tag/v1.1" },
            { "tag_name": "v2", "draft": true, "published_at": "2026-12-02T00:00:00Z",
              "html_url": "https://github.com/a/b/releases/tag/v2" },
            { "tag_name": "v0", "published_at": "2026-01-01T00:00:00Z", "html_url": "https://evil.com/a/b/releases/x" }
        ]);
        let found = releases_of("a/b", &said);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].published_on, "2026-12-01");
        assert_eq!(found[0].notes, "Fixed\nit");
    }

    #[test]
    fn a_tree_gives_its_files_and_a_package_its_install_scripts() {
        let tree = serde_json::json!({ "truncated": true, "tree": [
            { "path": "src", "type": "tree" },
            { "path": "src/a.rs", "type": "blob", "size": 12 },
            { "path": ".vivianne", "type": "blob", "size": 3 },
        ] });
        let facts = files_of(&tree);
        assert_eq!(
            facts.files,
            [("src/a.rs".to_owned(), 12), (".vivianne".to_owned(), 3)]
        );
        assert!(facts.truncated);
        let scripts =
            install_scripts(r#"{ "scripts": { "test": "jest", "postinstall": "node x.js" } }"#);
        assert_eq!(
            scripts,
            [("postinstall".to_owned(), "node x.js".to_owned())]
        );
        assert!(install_scripts("not json").is_empty());
    }
}
