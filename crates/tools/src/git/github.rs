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

/// A token: `saved` (from Settings) if there is one, else the environment, else what `gh auth token` says.
pub async fn token(saved: Option<String>) -> Option<String> {
    if let Some(t) = saved.filter(|t| !t.trim().is_empty()) {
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
    (!owner.is_empty() && !name.is_empty()).then(|| format!("{owner}/{name}"))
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
    let url = if path.starts_with("http") {
        path.clone()
    } else {
        format!("{API}{path}")
    };
    let mut req = client()
        .request(method, &url)
        .bearer_auth(&token)
        .header("Accept", accept)
        .header("X-GitHub-Api-Version", "2022-11-28");
    if let Some(b) = body {
        req = req.json(b);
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
    let text = resp
        .text()
        .await
        .map_err(|e| format!("unreadable response: {e}"))?;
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
