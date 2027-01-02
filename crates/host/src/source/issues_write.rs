//! Writing to an issue on a press: a new one with its body, labels and assignees, an edit in place, and a label the
//! repository lacks. What is sent is checked here, whatever the interface passed.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::github::{call, get, list, n, s};
use super::issues::Label;

const MOST_TITLE: usize = 256;
const MOST_BODY: usize = 60_000;
const MOST_LABELS: usize = 30;
const MOST_ASSIGNEES: usize = 10;
const MOST_LABEL_NAME: usize = 50;

/// A new issue.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct New {
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub assignees: Vec<String>,
}

/// What of an issue is changed: a field left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Edit {
    pub title: Option<String>,
    pub body: Option<String>,
    pub labels: Option<Vec<String>>,
    pub assignees: Option<Vec<String>>,
}

fn label_ok(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && name.chars().count() <= MOST_LABEL_NAME
        && !name.chars().any(char::is_control)
        && !name.contains(',')
}

fn login_ok(login: &str) -> bool {
    !login.is_empty()
        && login.len() <= 39
        && login
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

fn title_of(title: &str) -> Result<String, String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("Give the issue a title.".to_owned());
    }
    if title.chars().count() > MOST_TITLE {
        return Err("The title is too long.".to_owned());
    }
    Ok(title.to_owned())
}

fn body_of(body: &str) -> Result<String, String> {
    if body.chars().count() > MOST_BODY {
        return Err("The description is too long.".to_owned());
    }
    Ok(body.to_owned())
}

fn labels_of(labels: &[String]) -> Result<Vec<String>, String> {
    if labels.len() > MOST_LABELS || !labels.iter().all(|l| label_ok(l)) {
        return Err("Those are not labels this can set.".to_owned());
    }
    Ok(labels.iter().map(|l| l.trim().to_owned()).collect())
}

fn people_of(who: &[String]) -> Result<Vec<String>, String> {
    if who.len() > MOST_ASSIGNEES || !who.iter().all(|w| login_ok(w)) {
        return Err("Those are not people this can assign.".to_owned());
    }
    Ok(who.to_vec())
}

/// The JSON that makes a new issue.
///
/// # Errors
/// No title, or a field that is too long or not valid.
pub fn new_payload(new: &New) -> Result<Value, String> {
    let mut body = Map::new();
    body.insert("title".into(), json!(title_of(&new.title)?));
    if !new.body.trim().is_empty() {
        body.insert("body".into(), json!(body_of(&new.body)?));
    }
    if !new.labels.is_empty() {
        body.insert("labels".into(), json!(labels_of(&new.labels)?));
    }
    if !new.assignees.is_empty() {
        body.insert("assignees".into(), json!(people_of(&new.assignees)?));
    }
    Ok(Value::Object(body))
}

/// The JSON that changes an issue.
///
/// # Errors
/// Nothing to change, or a field that is too long or not valid.
pub fn edit_payload(edit: &Edit) -> Result<Value, String> {
    let mut body = Map::new();
    if let Some(title) = &edit.title {
        body.insert("title".into(), json!(title_of(title)?));
    }
    if let Some(text) = &edit.body {
        body.insert("body".into(), json!(body_of(text)?));
    }
    if let Some(labels) = &edit.labels {
        body.insert("labels".into(), json!(labels_of(labels)?));
    }
    if let Some(who) = &edit.assignees {
        body.insert("assignees".into(), json!(people_of(who)?));
    }
    if body.is_empty() {
        return Err("Nothing was changed.".to_owned());
    }
    Ok(Value::Object(body))
}

/// Files a new issue and gives its number.
///
/// # Errors
/// As [`new_payload`], or GitHub's refusal.
pub async fn create(root: &str, new: &New) -> Result<i64, String> {
    let made = call(
        root.to_owned(),
        "/repos/{repo}/issues".to_owned(),
        "POST",
        Some(new_payload(new)?),
        false,
    )
    .await?;
    Ok(n(&made, "number"))
}

/// Changes an issue.
///
/// # Errors
/// As [`edit_payload`], or GitHub's refusal.
pub async fn edit(root: &str, number: u64, edit: &Edit) -> Result<(), String> {
    call(
        root.to_owned(),
        format!("/repos/{{repo}}/issues/{number}"),
        "PATCH",
        Some(edit_payload(edit)?),
        false,
    )
    .await
    .map(drop)
}

/// The labels the repository has.
///
/// # Errors
/// GitHub's refusal.
pub async fn labels(root: &str) -> Result<Vec<Label>, String> {
    let found = get(root, "/repos/{repo}/labels?per_page=100".to_owned()).await?;
    Ok(list(&found)
        .iter()
        .map(|l| Label {
            name: s(l, "name").to_owned(),
            color: s(l, "color").to_owned(),
        })
        .collect())
}

/// The people an issue can be assigned to.
///
/// # Errors
/// GitHub's refusal.
pub async fn assignable(root: &str) -> Result<Vec<String>, String> {
    let found = get(root, "/repos/{repo}/assignees?per_page=100".to_owned()).await?;
    Ok(list(&found)
        .iter()
        .map(|a| s(a, "login").to_owned())
        .filter(|l| login_ok(l))
        .collect())
}

/// Makes a label the repository lacks. Only ever on a press: a missing label is offered, never made by itself.
///
/// # Errors
/// A name that is not one, or GitHub's refusal.
pub async fn make_label(root: &str, name: &str) -> Result<(), String> {
    if !label_ok(name) {
        return Err("That is not a label name.".to_owned());
    }
    call(
        root.to_owned(),
        "/repos/{repo}/labels".to_owned(),
        "POST",
        Some(json!({ "name": name.trim(), "color": "ededed" })),
        false,
    )
    .await
    .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_issue_is_sent_with_only_what_was_given() {
        let new = New {
            title: " Fix it ".into(),
            body: " ".into(),
            labels: vec!["bug".into()],
            assignees: vec![],
        };
        assert_eq!(
            new_payload(&new).unwrap(),
            json!({ "title": "Fix it", "labels": ["bug"] })
        );
        assert!(new_payload(&New::default()).is_err());
    }

    #[test]
    fn an_edit_sends_only_what_changed_and_refuses_nonsense() {
        let edit = Edit {
            labels: Some(vec!["priority: high".into()]),
            ..Edit::default()
        };
        assert_eq!(
            edit_payload(&edit).unwrap(),
            json!({ "labels": ["priority: high"] })
        );
        assert!(edit_payload(&Edit::default()).is_err());
        assert!(
            edit_payload(&Edit {
                title: Some("  ".into()),
                ..Edit::default()
            })
            .is_err()
        );
        assert!(
            edit_payload(&Edit {
                assignees: Some(vec!["a b".into()]),
                ..Edit::default()
            })
            .is_err()
        );
        assert!(
            edit_payload(&Edit {
                labels: Some(vec!["a,b".into()]),
                ..Edit::default()
            })
            .is_err()
        );
        assert!(
            edit_payload(&Edit {
                labels: Some(vec!["x".repeat(51)]),
                ..Edit::default()
            })
            .is_err()
        );
        assert!(
            edit_payload(&Edit {
                body: Some("x".repeat(MOST_BODY + 1)),
                ..Edit::default()
            })
            .is_err()
        );
        // Clearing the labels is a change.
        assert_eq!(
            edit_payload(&Edit {
                labels: Some(vec![]),
                ..Edit::default()
            })
            .unwrap(),
            json!({ "labels": [] })
        );
    }
}
