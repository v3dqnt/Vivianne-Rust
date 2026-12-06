//! One call to GitHub for a folder's repository, and reading what it answers. Only named operations in this module's
//! siblings reach an interface; a path is never taken from it.

use serde::Serialize;
use serde_json::Value;

/// A string field of GitHub's JSON, or empty.
#[must_use]
pub fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

#[must_use]
pub fn n(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(Value::as_i64).unwrap_or(0)
}

#[must_use]
pub fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// A string at a path of fields: `at(pr, &["user", "login"])`.
#[must_use]
pub fn at<'a>(v: &'a Value, path: &[&str]) -> &'a str {
    path.iter()
        .try_fold(v, |v, key| v.get(*key))
        .and_then(Value::as_str)
        .unwrap_or("")
}

#[must_use]
pub fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// The list under `key`.
#[must_use]
pub fn under<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    list(v.get(key).unwrap_or(&Value::Null))
}

/// Whether a list asked for `per_page` items and got that many, so there are probably more on GitHub.
#[must_use]
pub fn hit_cap(got: usize, per_page: usize) -> bool {
    got >= per_page
}

/// One page of a list on GitHub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing<T> {
    pub rows: Vec<T>,
    /// The page came back full, so GitHub has more than is listed.
    pub capped: bool,
}

/// One call to GitHub for the folder's repository, as the person.
pub async fn call(
    root: String,
    path: String,
    method: &'static str,
    body: Option<Value>,
    raw: bool,
) -> Result<Value, String> {
    vivianne_runtime::source_control::settings::github_allowed(std::path::Path::new(&root))?;
    let saved = vivianne_ai::host::stored_api_key("github");
    vivianne_tools::git::github::request(saved, &root, &path, method, body.as_ref(), raw).await
}

pub(super) async fn get(root: &str, path: String) -> Result<Value, String> {
    call(root.to_owned(), path, "GET", None, false).await
}

/// How many items a GitHub list has, without reading them.
pub async fn count(root: String, path: String) -> Result<u32, String> {
    vivianne_runtime::source_control::settings::github_allowed(std::path::Path::new(&root))?;
    let saved = vivianne_ai::host::stored_api_key("github");
    vivianne_tools::git::github::count(saved, &root, &path).await
}

/// `owner/name` of the folder's `origin`.
pub async fn repository(root: &str) -> Result<String, String> {
    vivianne_tools::git::github::repo(root).await
}

/// Opens or closes the issue or pull request at `path`.
pub(super) async fn set_state(root: &str, path: String, open: bool) -> Result<(), String> {
    let state = if open { "open" } else { "closed" };
    call(
        root.to_owned(),
        path,
        "PATCH",
        Some(serde_json::json!({ "state": state })),
        false,
    )
    .await
    .map(drop)
}

/// A comment on an issue or a pull request. An empty one is not sent.
pub async fn comment(root: &str, number: u64, text: &str) -> Result<(), String> {
    let text = text.trim();
    if text.is_empty() {
        return Err("Write a comment first.".to_owned());
    }
    let path = format!("/repos/{{repo}}/issues/{number}/comments");
    call(
        root.to_owned(),
        path,
        "POST",
        Some(serde_json::json!({ "body": text })),
        false,
    )
    .await
    .map(drop)
}

/// Something said on a pull request or an issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub id: i64,
    pub who: String,
    /// "approved 2 days ago", or only when.
    pub when: String,
    /// Markdown; empty for a review with nothing written.
    pub text: String,
}

pub(super) fn said(v: &Value, now: i64) -> Said {
    Said {
        id: n(v, "id"),
        who: at(v, &["user", "login"]).to_owned(),
        when: vivianne_tools::git::time::ago(s(v, "created_at"), now),
        text: s(v, "body").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_json_is_read_without_panicking_on_gaps() {
        let v: Value = serde_json::json!({ "title": "x", "user": { "login": "me" }, "n": 3 });
        assert_eq!(
            (
                s(&v, "title"),
                s(&v, "missing"),
                at(&v, &["user", "login"]),
                at(&v, &["user", "x", "y"]),
                n(&v, "n")
            ),
            ("x", "", "me", "", 3)
        );
        assert!(list(&v).is_empty() && under(&v, "none").is_empty());
    }

    #[test]
    fn a_full_page_is_a_cut_list() {
        assert!(hit_cap(50, 50));
        assert!(!hit_cap(49, 50));
        assert!(!hit_cap(0, 50));
    }

    #[tokio::test]
    async fn an_empty_comment_is_not_sent() {
        assert_eq!(
            comment(".", 1, "  \n").await,
            Err("Write a comment first.".to_owned())
        );
    }
}
