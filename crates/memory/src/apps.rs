//! What micro-apps keep in a project's memory (the app API's `memory.write` and `memory.search`).
//!
//! An app's note is kept in the project's memory, never the person's own, marked with the app's id and as something
//! read. Only what the person said stands in every prompt, so an app cannot write standing orders (R4.3).

use crate::facts::{About, Ask, Kept, New, Source};
use crate::state::state_snapshot;
use crate::stores;

const OFF: &str = "memory is off for this project";

/// Saves `text` from app `app` in project `root`. Secrets are refused as for any memory.
///
/// # Errors
/// Memory is off, the text holds a secret, or it could not be written.
pub async fn remember(root: &str, app: &str, text: &str) -> Result<(), String> {
    if !state_snapshot(root).await.enabled {
        return Err(OFF.to_owned());
    }
    let new = New {
        about: About::Me,
        of: None,
        slot: None,
        value: String::new(),
        text: format!("[noted by the micro-app {app}] {}", text.trim()),
        source: Source::Seen,
        began: None,
        ended: None,
        learned: None,
        evidence: Some(format!("the micro-app {app}")),
    };
    match stores::with(root, move |m| m.remember(new)).await? {
        Kept::Refused(why) => Err(why.to_owned()),
        _ => Ok(()),
    }
}

/// Up to `limit` of project `root`'s facts matching `query`, by their words. The person's own memory, their
/// conversations and what is private are never included.
///
/// # Errors
/// Memory is off.
pub async fn search(root: &str, query: &str, limit: usize) -> Result<Vec<String>, String> {
    if !state_snapshot(root).await.enabled {
        return Err(OFF.to_owned());
    }
    let request = query.to_owned();
    let found = stores::look(root, move |m| {
        m.recall(&Ask {
            request: &request,
            limit,
            as_of: None,
        })
    })
    .await;
    Ok(found
        .hits
        .into_iter()
        .filter(|h| !h.private)
        .map(|h| h.text)
        .collect())
}
