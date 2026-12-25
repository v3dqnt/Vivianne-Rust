//! Submitting a pending review: the comments the person held in the app, posted to GitHub in one go as a comment, an
//! approval or a request for changes. What is posted is checked here before it leaves, whatever the interface sent.

use serde::Deserialize;
use serde_json::{Value, json};
use vivianne_runtime::review::findings::safe_path;

use super::github::call;

/// Comments in one review, and the longest of a body.
const MOST_COMMENTS: usize = 100;
const MOST_BODY: usize = 4_000;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Comment {
    pub path: String,
    pub line: u32,
    pub body: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Submission {
    /// `comment`, `approve` or `requestChanges`.
    pub event: String,
    /// What is said on top of the line comments.
    pub body: String,
    /// The commit the person was looking at: the lines are of it.
    pub head: String,
    pub comments: Vec<Comment>,
}

fn event_word(event: &str) -> Option<&'static str> {
    match event {
        "comment" => Some("COMMENT"),
        "approve" => Some("APPROVE"),
        "requestChanges" => Some("REQUEST_CHANGES"),
        _ => None,
    }
}

fn is_commit(head: &str) -> bool {
    matches!(head.len(), 40 | 64) && head.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The JSON GitHub is sent, or why nothing is sent.
///
/// # Errors
/// An event that is not one, nothing to say, too many or too long comments, a path that is not the project's, a line
/// that is not one, or a commit that is not one.
pub fn payload(submission: &Submission) -> Result<Value, String> {
    let event = event_word(&submission.event).ok_or("That is not a way to submit a review.")?;
    let body = submission.body.trim();
    if body.chars().count() > MOST_BODY {
        return Err("The summary is too long.".to_owned());
    }
    if submission.comments.len() > MOST_COMMENTS {
        return Err(format!(
            "A review holds at most {MOST_COMMENTS} line comments."
        ));
    }
    if event != "APPROVE" && body.is_empty() && submission.comments.is_empty() {
        return Err("Write something first: a summary or a comment on a line.".to_owned());
    }
    if event == "REQUEST_CHANGES" && body.is_empty() {
        return Err("Say what needs to change in the summary.".to_owned());
    }
    if !is_commit(&submission.head) {
        return Err("The commit of this pull request is not known: read it again.".to_owned());
    }
    let mut comments = Vec::new();
    for comment in &submission.comments {
        let text = comment.body.trim();
        let path =
            safe_path(&comment.path).ok_or("A comment names a file that is not in the project.")?;
        if text.is_empty() || text.chars().count() > MOST_BODY || comment.line == 0 {
            return Err(format!(
                "The comment on {path} is empty, too long or on no line."
            ));
        }
        comments.push(json!({ "path": path, "line": comment.line, "side": "RIGHT", "body": text }));
    }
    Ok(json!({ "event": event, "body": body, "commit_id": submission.head, "comments": comments }))
}

/// Posts the review to pull request `number`.
///
/// # Errors
/// As [`payload`], or GitHub's refusal.
pub async fn submit(root: &str, number: u64, submission: &Submission) -> Result<String, String> {
    let body = payload(submission)?;
    call(
        root.to_owned(),
        format!("/repos/{{repo}}/pulls/{number}/reviews"),
        "POST",
        Some(body),
        false,
    )
    .await?;
    let count = submission.comments.len();
    let verb = match submission.event.as_str() {
        "approve" => "Approved",
        "requestChanges" => "Requested changes on",
        _ => "Reviewed",
    };
    Ok(match count {
        0 => format!("{verb} #{number}."),
        1 => format!("{verb} #{number} with 1 line comment."),
        n => format!("{verb} #{number} with {n} line comments."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "0123456789abcdef0123456789abcdef01234567";

    fn one(event: &str, body: &str, comments: Vec<Comment>) -> Submission {
        Submission {
            event: event.into(),
            body: body.into(),
            head: HEAD.into(),
            comments,
        }
    }

    fn line(path: &str, at: u32, body: &str) -> Comment {
        Comment {
            path: path.into(),
            line: at,
            body: body.into(),
        }
    }

    #[test]
    fn what_is_posted_is_exactly_what_was_held() {
        let sent = payload(&one(
            "requestChanges",
            " Please fix. ",
            vec![line("src/a.rs", 4, " off by one ")],
        ))
        .unwrap();
        assert_eq!(
            sent,
            json!({ "event": "REQUEST_CHANGES", "body": "Please fix.", "commit_id": HEAD,
                    "comments": [{ "path": "src/a.rs", "line": 4, "side": "RIGHT", "body": "off by one" }] })
        );
        assert!(payload(&one("approve", "", Vec::new())).is_ok());
    }

    #[test]
    fn an_empty_or_malformed_review_is_not_sent() {
        assert!(payload(&one("comment", " ", Vec::new())).is_err());
        assert!(payload(&one("requestChanges", "", vec![line("a.rs", 1, "x")])).is_err());
        assert!(payload(&one("merge", "x", Vec::new())).is_err());
        assert!(payload(&one("comment", "x", vec![line("../a.rs", 1, "x")])).is_err());
        assert!(payload(&one("comment", "x", vec![line("a.rs", 0, "x")])).is_err());
        assert!(payload(&one("comment", "x", vec![line("a.rs", 1, " ")])).is_err());
        let many: Vec<Comment> = (0..=MOST_COMMENTS)
            .map(|n| line("a.rs", 1 + u32::try_from(n).unwrap_or(0), "x"))
            .collect();
        assert!(payload(&one("comment", "x", many)).is_err());
        let mut bad = one("comment", "x", Vec::new());
        bad.head = "main".into();
        assert!(payload(&bad).is_err());
    }
}
