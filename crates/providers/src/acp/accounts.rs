//! Who each coding agent says it is signed in as: the account it pushes in `_auth/status_update` (Claude Code and
//! Codex both do). The latest of each is kept in `~/.viv/acp-accounts.json`, so the Usage page can show it without
//! starting any agent. It stays on this computer: nothing here goes to telemetry.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vivianne_ai::paths::{viv_home_path, write_json_atomic};

/// What an agent says of the sign-in it is using.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[allow(clippy::doc_markdown)]
pub struct Account {
    /// `account` (a plan), `api_key`, `gateway`, `external` or `none` (signed out).
    pub kind: String,
    /// The agent's own name for it: "Claude Max", "ChatGPT Plus", "OpenAI API key".
    pub label: String,
    #[serde(default)]
    pub email: Option<String>,
    /// The plan as the vendor spells it.
    #[serde(default)]
    pub plan: Option<String>,
    #[serde(default)]
    pub organization: Option<String>,
    /// When the agent last said so, in seconds since 1970.
    #[serde(default)]
    pub seen_at: u64,
}

type All = BTreeMap<String, Account>;

static KEPT: Mutex<Option<All>> = Mutex::new(None);

fn path() -> std::path::PathBuf {
    viv_home_path(&["acp-accounts.json"])
}

fn with<T>(act: impl FnOnce(&mut All) -> T) -> T {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    act(kept.get_or_insert_with(|| {
        std::fs::read_to_string(path())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }))
}

fn parse(params: &Value, now: u64) -> Option<Account> {
    let status = params.get("authStatus")?;
    let text = |of: &Value, key: &str| {
        of.get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(120).collect::<String>())
    };
    let account = status.get("account").cloned().unwrap_or(Value::Null);
    Some(Account {
        kind: text(status, "kind")?,
        label: text(status, "label").unwrap_or_default(),
        email: text(&account, "email"),
        plan: text(&account, "plan"),
        organization: text(&account, "organization"),
        seen_at: now,
    })
}

/// Keeps `account` as the agent's latest. True when it says something new, so it is worth writing down.
fn take(all: &mut All, harness: &str, account: Account) -> bool {
    let new = all.get(harness).is_none_or(|old| {
        Account {
            seen_at: account.seen_at,
            ..old.clone()
        } != account
    });
    all.insert(harness.to_owned(), account);
    new
}

/// Takes in an `_auth/status_update` from `harness`.
pub(super) fn note(harness: &str, params: &Value) {
    let Some(account) = parse(params, super::limits::now()) else {
        return;
    };
    with(|all| {
        if take(all, harness, account)
            && let Err(why) = write_json_atomic(&path(), all)
        {
            super::conn::trace(
                "harness",
                format!("couldn't save the agent accounts: {why}"),
            );
        }
    });
}

/// The accounts the agents have reported, by agent id. Reads a file at most once, and starts nothing.
#[must_use]
pub fn accounts() -> BTreeMap<String, Account> {
    with(|all| all.clone())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_claude_account_is_read() {
        let params = json!({ "authStatus": { "kind": "account", "label": "Claude Max", "account":
            { "plan": "max", "email": "someone@example.com", "organization": "Example Org" } } });
        assert_eq!(
            parse(&params, 50),
            Some(Account {
                kind: "account".into(),
                label: "Claude Max".into(),
                email: Some("someone@example.com".into()),
                plan: Some("max".into()),
                organization: Some("Example Org".into()),
                seen_at: 50,
            })
        );
    }

    #[test]
    fn a_key_or_a_sign_out_has_no_account_and_junk_is_nothing() {
        let key = json!({ "authStatus": { "kind": "api_key", "label": "OpenAI API key" } });
        assert!(parse(&key, 1).is_some_and(|a| a.email.is_none() && a.label == "OpenAI API key"));
        let out = json!({ "authStatus": { "kind": "none", "label": "Not logged in" } });
        assert!(parse(&out, 1).is_some_and(|a| a.kind == "none"));
        assert_eq!(parse(&json!({ "state": "authenticated" }), 1), None);
    }

    #[test]
    fn a_later_word_replaces_the_account_and_the_same_one_changes_nothing() {
        let mut all = All::new();
        let first = Account {
            kind: "account".into(),
            label: "ChatGPT Plus".into(),
            seen_at: 1,
            ..Account::default()
        };
        assert!(take(&mut all, "codex-acp", first.clone()));
        assert!(!take(
            &mut all,
            "codex-acp",
            Account {
                seen_at: 2,
                ..first.clone()
            }
        ));
        assert_eq!(all["codex-acp"].seen_at, 2);
        assert!(take(
            &mut all,
            "codex-acp",
            Account {
                label: "ChatGPT Pro".into(),
                ..first
            }
        ));
    }
}
