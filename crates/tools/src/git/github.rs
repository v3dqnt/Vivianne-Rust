//! The Git tab's window onto GitHub: one REST call for the repository of a folder. These are the user's own
//! clicks, so writes are not gated here (the agent's GitHub tool is another matter). The token comes from the
//! first place that has one: the one saved in Settings, `GITHUB_TOKEN` / `GH_TOKEN`, then the `gh` login.

use std::sync::OnceLock;
use std::time::Duration;

use serde_json::Value;

use super::git;
use crate::proc::quiet;

const API: &str = "https://api.github.com";

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent("vivianne")
            .timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default()
    })
}

/// The `gh` login, asked once per process.
static GH: tokio::sync::OnceCell<Option<String>> = tokio::sync::OnceCell::const_new();

/// A token: `saved` (from Settings) if there is one, else the one from signing in to GitHub with a code, else the
/// environment, else what `gh auth token` says.
pub async fn token(saved: Option<String>) -> Option<String> {
    if let Some(t) = saved.filter(|t| !t.trim().is_empty()) {
        return Some(t);
    }
    if let Some(t) = crate::connections::github_login::access_token().await {
        return Some(t);
    }
    for var in ["GITHUB_TOKEN", "GH_TOKEN"] {
        if let Ok(t) = std::env::var(var)
            && !t.trim().is_empty()
        {
            return Some(t.trim().to_owned());
        }
    }
    GH.get_or_init(|| async {
        let gh = which::which("gh").ok()?;
        let out = tokio::time::timeout(
            Duration::from_secs(10),
            quiet(gh)
                .args(["auth", "token"])
                .stdin(std::process::Stdio::null())
                .kill_on_drop(true)
                .output(),
        )
        .await
        .ok()?
        .ok()?;
        let t = String::from_utf8_lossy(&out.stdout).trim().to_owned();
        (out.status.success() && !t.is_empty()).then_some(t)
    })
    .await
    .clone()
}

/// `owner/name` from a remote URL, https or ssh.
#[must_use]
pub fn parse_remote(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    let url = url.strip_suffix(".git").unwrap_or(url);
    let rest = [
        "https://github.com/",
        "http://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|prefix| url.strip_prefix(prefix))?;
    let mut parts = rest.split('/');
    let (owner, name) = (parts.next()?.trim(), parts.next()?.trim());
    let fine = |s: &str| {
        !s.is_empty()
            && s != "."
            && s != ".."
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
    };
    (fine(owner) && fine(name)).then(|| format!("{owner}/{name}"))
}

/// The repository `origin` names in `cwd`.
///
/// # Errors
/// There is no origin, or it is not on GitHub.
pub async fn repo(cwd: &str) -> Result<String, String> {
    let url = git(cwd, &["remote", "get-url", "origin"])
        .await
        .map_err(|_| "This folder has no GitHub 'origin' remote.".to_owned())?;
    parse_remote(&url).ok_or_else(|| format!("origin ({url}) isn't a GitHub repository."))
}

/// One REST call. `{repo}` in `path` becomes the folder's `owner/name`. `raw` returns the body as text (job
/// logs).
///
/// # Errors
/// No credentials, a failed request, or GitHub's own refusal with its message.
pub async fn request(
    saved_token: Option<String>,
    cwd: &str,
    path: &str,
    method: &str,
    body: Option<&Value>,
    raw: bool,
) -> Result<Value, String> {
    request_with_link(saved_token, cwd, path, method, body, raw, JSON)
        .await
        .map(|(value, _)| value)
}

/// What an ordinary answer is asked for as.
const JSON: &str = "application/vnd.github+json";

/// The whole diff of the pull request at `path` (`/repos/{owner}/{name}/pulls/{number}`).
///
/// # Errors
/// As [`request`].
pub async fn pull_diff(
    saved_token: Option<String>,
    cwd: &str,
    path: &str,
) -> Result<String, String> {
    match request_with_link(
        saved_token.clone(),
        cwd,
        path,
        "GET",
        None,
        true,
        "application/vnd.github.diff",
    )
    .await
    {
        Ok((diff, _)) => Ok(diff.as_str().unwrap_or_default().to_owned()),
        // GitHub will not make one diff of more than 300 files (406): the files list has no such limit.
        Err(error) if error.starts_with("GitHub returned 406") => {
            diff_from_files(saved_token, cwd, path).await
        }
        Err(error) => Err(error),
    }
}

/// Files at most this many pages of 100 are read when a diff is too big to be had whole.
const FILE_PAGES: u32 = 10;

/// The pull request's diff put together from its files list, a page at a time.
async fn diff_from_files(
    saved_token: Option<String>,
    cwd: &str,
    path: &str,
) -> Result<String, String> {
    let mut files = Vec::new();
    for page in 1..=FILE_PAGES {
        let (body, _) = request_with_link(
            saved_token.clone(),
            cwd,
            &format!("{path}/files?per_page=100&page={page}"),
            "GET",
            None,
            false,
            JSON,
        )
        .await?;
        let got = body.as_array().cloned().unwrap_or_default();
        let last = got.len() < 100;
        files.extend(got);
        if last {
            break;
        }
    }
    Ok(diff_of_files(&files))
}

/// A unified diff, as `git diff` writes it, from the entries of a pull request's files list. A file with no `patch`
/// (a binary, or a change too big for GitHub to show) is written as a binary one, so the reviewer is told it was left out.
#[must_use]
#[allow(clippy::format_push_string, clippy::semicolon_if_nothing_returned)]
pub fn diff_of_files(files: &[Value]) -> String {
    let mut out = String::new();
    for file in files {
        let name = file
            .get("filename")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let before = file
            .get("previous_filename")
            .and_then(Value::as_str)
            .unwrap_or(name);
        out.push_str(&format!("diff --git a/{before} b/{name}\n"));
        match file.get("patch").and_then(Value::as_str) {
            Some(patch) if !patch.is_empty() => {
                out.push_str(&format!("--- a/{before}\n+++ b/{name}\n{patch}\n"))
            }
            _ => out.push_str(&format!("Binary files a/{before} and b/{name} differ\n")),
        }
    }
    out
}

/// How many items a list has without reading them: ask for one per page and read the last page's number from the
/// `Link` header (a list that fits one page has none, so its own length is the answer).
///
/// # Errors
/// As [`request`].
pub async fn count(saved_token: Option<String>, cwd: &str, path: &str) -> Result<u32, String> {
    let (body, link) = request_with_link(saved_token, cwd, path, "GET", None, false, JSON).await?;
    Ok(link.as_deref().and_then(last_page).unwrap_or_else(|| {
        body.as_array()
            .map_or(0, |items| u32::try_from(items.len()).unwrap_or(u32::MAX))
    }))
}

/// The number of the last page in a `Link` header: `<...&page=345>; rel="last"` is 345.
#[must_use]
pub fn last_page(link: &str) -> Option<u32> {
    let part = link.split(',').find(|part| part.contains("rel=\"last\""))?;
    let url = part.split_once('<')?.1.split_once('>')?.0;
    let query = url.split_once('?')?.1;
    query
        .split('&')
        .find_map(|pair| pair.strip_prefix("page=")?.parse().ok())
}

/// How many answers are kept at most.
const KEPT_MOST: usize = 256;

/// GitHub's answers to reads, kept with their `ETag` while the app runs. Asking again with `If-None-Match` gets
/// `304 Not Modified` when nothing changed: quick, and not counted against the rate limit. Each is kept per token,
/// so one account never sees what was read for another.
#[derive(Default)]
struct Kept {
    answers: std::collections::HashMap<String, (String, String, Option<String>)>,
    order: std::collections::VecDeque<String>,
}

impl Kept {
    fn key(url: &str, accept: &str, token: &str) -> String {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        token.hash(&mut hasher);
        format!("{:x} {accept} {url}", hasher.finish())
    }

    fn tag(&self, key: &str) -> Option<String> {
        self.answers.get(key).map(|(tag, _, _)| tag.clone())
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.answers.len()
    }

    /// Takes in an answer. For `304`, gives back the body and `Link` that were kept.
    fn answered(
        &mut self,
        key: &str,
        status: u16,
        tag: Option<&str>,
        text: &str,
        link: Option<&str>,
    ) -> Option<(String, Option<String>)> {
        if status == 304 {
            return self
                .answers
                .get(key)
                .map(|(_, text, link)| (text.clone(), link.clone()));
        }
        self.order.retain(|k| k != key);
        match tag.filter(|_| (200..300).contains(&status)) {
            Some(tag) => {
                self.answers.insert(
                    key.to_owned(),
                    (tag.to_owned(), text.to_owned(), link.map(str::to_owned)),
                );
                self.order.push_back(key.to_owned());
                while self.answers.len() > KEPT_MOST {
                    if let Some(oldest) = self.order.pop_front() {
                        self.answers.remove(&oldest);
                    }
                }
            }
            None => {
                self.answers.remove(key);
            }
        }
        None
    }
}

fn kept() -> &'static std::sync::Mutex<Kept> {
    static KEPT: std::sync::OnceLock<std::sync::Mutex<Kept>> = std::sync::OnceLock::new();
    KEPT.get_or_init(Default::default)
}

/// The address to ask. The request carries the person's token, so it only ever goes to GitHub's API.
fn api_url(path: &str) -> Result<String, String> {
    if path.starts_with('/') {
        Ok(format!("{API}{path}"))
    } else if path
        .strip_prefix(API)
        .is_some_and(|rest| rest.starts_with('/'))
    {
        Ok(path.to_owned())
    } else {
        Err(format!("not a GitHub API address: {path}"))
    }
}

#[allow(clippy::collapsible_if)]
async fn request_with_link(
    saved_token: Option<String>,
    cwd: &str,
    path: &str,
    method: &str,
    body: Option<&Value>,
    raw: bool,
    accept: &str,
) -> Result<(Value, Option<String>), String> {
    let token = token(saved_token)
        .await
        .ok_or("No GitHub credentials: sign in with `gh auth login`, set GITHUB_TOKEN, or add a token in Settings.")?;
    let path = if path.contains("{repo}") {
        path.replace("{repo}", &repo(cwd).await?)
    } else {
        path.to_owned()
    };
    let method = reqwest::Method::from_bytes(method.to_ascii_uppercase().as_bytes())
        .map_err(|e| e.to_string())?;
    let url = api_url(&path)?;
    let read = method == reqwest::Method::GET;
    let key = Kept::key(&url, accept, &token);
    let tag = if read {
        kept().lock().ok().and_then(|k| k.tag(&key))
    } else {
        None
    };
    let mut req = client()
        .request(method, &url)
        .bearer_auth(&token)
        .header("Accept", accept)
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(b) = body {
        req = req.json(b);
    }
    if let Some(tag) = &tag {
        req = req.header("If-None-Match", tag);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("request failed: {e}"))?;
    let status = resp.status().as_u16();
    let link = resp
        .headers()
        .get("link")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let etag = resp
        .headers()
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let mut text = resp
        .text()
        .await
        .map_err(|e| format!("unreadable response: {e}"))?;
    let (mut status, mut link) = (status, link);
    if read && let Ok(mut kept) = kept().lock() {
        if let Some((again, again_link)) =
            kept.answered(&key, status, etag.as_deref(), &text, link.as_deref())
        {
            (status, text, link) = (200, again, again_link);
        }
    }
    if !(200..300).contains(&status) {
        let message = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| v.get("message")?.as_str().map(str::to_owned))
            .unwrap_or_else(|| text.chars().take(300).collect());
        return Err(format!("GitHub returned {status}: {message} ({path})"));
    }
    if raw {
        return Ok((Value::String(text), link));
    }
    if text.trim().is_empty() {
        return Ok((Value::Null, link));
    }
    serde_json::from_str(&text)
        .map(|value| (value, link))
        .map_err(|e| format!("bad JSON from GitHub: {e}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_answer_github_says_has_not_changed_is_the_one_kept_and_one_for_another_token_is_not_used()
    {
        let mut kept = Kept::default();
        let key = Kept::key("https://api.github.com/repos/o/r/pulls", "json", "token-a");
        assert_eq!(kept.tag(&key), None);
        kept.answered(&key, 200, Some("\"v1\""), "[1]", None);
        assert_eq!(kept.tag(&key).as_deref(), Some("\"v1\""));
        assert_eq!(
            kept.answered(&key, 304, None, "", None),
            Some(("[1]".to_owned(), None))
        );
        let other = Kept::key("https://api.github.com/repos/o/r/pulls", "json", "token-b");
        assert_eq!(kept.tag(&other), None);
        // A new answer replaces it; one with no tag is not kept.
        kept.answered(&key, 200, None, "[2]", None);
        assert_eq!(kept.tag(&key), None);
        for n in 0..(KEPT_MOST + 10) {
            let k = Kept::key(&format!("https://api.github.com/{n}"), "json", "t");
            kept.answered(&k, 200, Some("\"e\""), "{}", None);
        }
        assert!(kept.len() <= KEPT_MOST);
    }

    use super::*;

    #[test]
    fn the_last_page_is_read_from_the_link_header() {
        let link = "<https://api.github.com/repositories/1/pulls?state=open&per_page=1&page=2>; rel=\"next\",                     <https://api.github.com/repositories/1/pulls?state=open&per_page=1&page=345>; rel=\"last\"";
        assert_eq!(last_page(link), Some(345));
        // `per_page=1` is not the page.
        assert_eq!(
            last_page("<https://x/y?per_page=1&page=7>; rel=\"last\""),
            Some(7)
        );
        // On the last page itself there is no "last" link.
        assert_eq!(last_page("<https://x/y?page=1>; rel=\"prev\""), None);
        assert_eq!(last_page(""), None);
    }

    #[test]
    fn a_diff_too_big_to_fetch_is_put_together_from_the_files_list() {
        let files = vec![
            serde_json::json!({ "filename": "a.rs", "patch": "@@ -1 +1 @@\n-old\n+new" }),
            serde_json::json!({ "filename": "img.png" }),
            serde_json::json!({ "filename": "b.rs", "previous_filename": "c.rs", "patch": "@@ -1 +1 @@\n-x\n+y" }),
        ];
        let want = [
            "diff --git a/a.rs b/a.rs",
            "--- a/a.rs",
            "+++ b/a.rs",
            "@@ -1 +1 @@",
            "-old",
            "+new",
            "diff --git a/img.png b/img.png",
            "Binary files a/img.png and b/img.png differ",
            "diff --git a/c.rs b/b.rs",
            "--- a/c.rs",
            "+++ b/b.rs",
            "@@ -1 +1 @@",
            "-x",
            "+y",
            "",
        ];
        assert_eq!(diff_of_files(&files), want.join("\n"));
    }

    #[test]
    fn an_owner_or_name_that_climbs_out_of_the_repos_path_is_refused() {
        assert_eq!(parse_remote("https://github.com/../user"), None);
        assert_eq!(parse_remote("https://github.com/o/.."), None);
        assert_eq!(parse_remote("https://github.com/o/r%2f"), None);
        assert_eq!(parse_remote("https://github.com/o/r"), Some("o/r".into()));
    }

    #[test]
    fn remotes_in_every_form_name_the_repository() {
        for url in [
            "https://github.com/o/r.git",
            "https://github.com/o/r",
            "git@github.com:o/r.git",
            "ssh://git@github.com/o/r.git",
            "https://github.com/o/r/",
        ] {
            assert_eq!(parse_remote(url).as_deref(), Some("o/r"), "{url}");
        }
        assert_eq!(parse_remote("https://gitlab.com/o/r.git"), None);
        assert_eq!(parse_remote("https://github.com/o"), None);
    }
}

#[cfg(test)]
mod address_tests {
    #[test]
    fn the_token_only_goes_to_the_api() {
        assert!(super::api_url("/repos/a/b").is_ok());
        assert!(super::api_url("https://api.github.com/repos/a/b?page=2").is_ok());
        assert!(super::api_url("https://api.github.com.evil.test/x").is_err());
        assert!(super::api_url("http://api.github.com/x").is_err());
        assert!(super::api_url("@evil.test/x").is_err());
    }
}
