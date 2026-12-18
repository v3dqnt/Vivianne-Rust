//! Questions a micro-app's session cannot answer for itself: the person answers them. Each is a small file in
//! `<home>/apps/approvals/`, written by the run and answered with `viv apps allow <key>` or `viv apps deny <key>`. An
//! answer that does not come in time is a refusal (R4.2: fail closed). The app never sees or answers these (R4.1).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;

/// How long the person has before an unanswered question is refused.
pub const WAIT: Duration = Duration::from_mins(5);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Pending {
    pub key: String,
    pub app: String,
    pub session: String,
    /// What the agent wants to do, as the approval card says it.
    pub title: String,
    /// `None` until the person answers.
    #[serde(default)]
    pub allow: Option<bool>,
}

fn folder(home: &Path) -> PathBuf {
    home.join("apps").join("approvals")
}

fn file(home: &Path, key: &str) -> PathBuf {
    folder(home).join(format!("{key}.json"))
}

/// A key is what the person types, so it must be short and plain.
fn valid(key: &str) -> bool {
    !key.is_empty() && key.len() <= 40 && key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Every question waiting for the person.
#[must_use]
pub fn list(home: &Path) -> Vec<Pending> {
    let mut all: Vec<Pending> = std::fs::read_dir(folder(home))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|t| serde_json::from_str::<Pending>(&t).ok())
        .filter(|p| p.allow.is_none())
        .collect();
    all.sort_by(|a, b| a.key.cmp(&b.key));
    all
}

/// Records the person's answer to `key`. An error when there is no such question.
pub fn decide(home: &Path, key: &str, allow: bool) -> Result<(), String> {
    if !valid(key) {
        return Err("not an approval key".to_owned());
    }
    let path = file(home, key);
    let mut p: Pending = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or_else(|| format!("no question waits under {key}"))?;
    p.allow = Some(allow);
    std::fs::write(&path, serde_json::to_string(&p).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

/// Puts a question to the person and waits for the answer: `true` only when they allowed it. Refused when it cannot
/// be written, when `wait` passes, or when `cancel` fires. The file is removed either way.
pub async fn ask(
    home: &Path,
    app: &str,
    session: &str,
    title: &str,
    wait: Duration,
    cancel: &CancellationToken,
) -> bool {
    let key = crate::server::new_secret(6).to_lowercase();
    let pending = Pending {
        key: key.clone(),
        app: app.to_owned(),
        session: session.to_owned(),
        title: title.chars().take(400).collect(),
        allow: None,
    };
    let _ = std::fs::create_dir_all(folder(home));
    let path = file(home, &key);
    let Ok(text) = serde_json::to_string(&pending) else {
        return false;
    };
    if std::fs::write(&path, text).is_err() {
        return false;
    }
    let deadline = tokio::time::Instant::now() + wait;
    let allowed = loop {
        if cancel.is_cancelled() || tokio::time::Instant::now() >= deadline {
            break false;
        }
        if let Some(p) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<Pending>(&t).ok())
            && let Some(answer) = p.allow
        {
            break answer;
        }
        tokio::select! {
            () = cancel.cancelled() => {}
            () = tokio::time::sleep(Duration::from_millis(250)) => {}
        }
    };
    let _ = std::fs::remove_file(&path);
    allowed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("viv-appr-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[tokio::test]
    async fn the_person_allows_denies_or_does_not_answer() {
        let h = home("ask");
        let cancel = CancellationToken::new();
        for (answer, expect) in [(Some(true), true), (Some(false), false)] {
            let (h2, c2) = (h.clone(), cancel.clone());
            let run = tokio::spawn(async move {
                ask(&h2, "kit", "s1", "edit a.rs", Duration::from_secs(5), &c2).await
            });
            let key = loop {
                if let Some(p) = list(&h).first() {
                    break p.key.clone();
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            };
            assert_eq!(list(&h)[0].title, "edit a.rs");
            decide(&h, &key, answer.unwrap()).unwrap();
            assert_eq!(run.await.unwrap(), expect);
            assert!(list(&h).is_empty());
        }
        // No answer in time: refused.
        assert!(!ask(&h, "kit", "s1", "x", Duration::from_millis(300), &cancel).await);
        assert!(list(&h).is_empty());
        // Cancelled: refused at once.
        let stopped = CancellationToken::new();
        stopped.cancel();
        assert!(!ask(&h, "kit", "s1", "x", Duration::from_secs(5), &stopped).await);
        assert!(decide(&h, "../x", true).is_err());
        assert!(decide(&h, "nope", true).is_err());
        let _ = std::fs::remove_dir_all(&h);
    }
}
