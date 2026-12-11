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

const API: &str = "https://api.github.com";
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

    async fn get(&self, repo: &str, what: &str) -> Result<Value, String> {
        // Only a name `repository::parse` gives back unchanged goes into the address.
        if repository::parse(repo).as_deref() != Some(repo) {
            return Err("not a repository name".to_owned());
        }
        let mut request = self
            .client
            .get(format!("{API}/repos/{repo}/{what}"))
            .header("accept", "application/vnd.github+json");
        if let Some(token) = &self.token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        let mut reply = request
            .send()
            .await
            .map_err(|e| e.without_url().to_string())?;
        if !reply.status().is_success() {
            return Err(format!("GitHub answered {}", reply.status()));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = reply
            .chunk()
            .await
            .map_err(|e| e.without_url().to_string())?
        {
            if bytes.len() + chunk.len() > MAX_REPLY {
                return Err("GitHub's answer was too large".to_owned());
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| "GitHub's answer is not understood".to_owned())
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
}
