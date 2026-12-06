//! The coding agents on the Usage page: what each last said of its limits, and what it used in the range. Opening
//! the page starts none of them. An interface is not told the account, its email or its plan (R4.8): only whether
//! the agent is signed in and by what kind of sign-in.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use vivianne_providers::acp::{self, Account, Limit};

use super::format;
use super::report::{History, Report, Sum};

/// The agents that always have a card, used or not.
const ALWAYS: [&str; 2] = ["claude-acp", "codex-acp"];

/// What the agents have said, by agent id.
#[derive(Debug, Clone, Default)]
pub struct Said {
    pub accounts: BTreeMap<String, Account>,
    pub limits: BTreeMap<String, Vec<Limit>>,
    /// Agents last found signed in, whether or not they have told of an account.
    pub found: BTreeSet<String>,
}

/// Which of the agents that can have a card were last found signed in. Reads files, so not for the render path.
#[must_use]
pub fn found_signed_in(history: &History) -> BTreeSet<String> {
    let report = super::report::build(history, None, |_, _, _| None);
    ids(&report, &acp::accounts())
        .into_iter()
        .filter(|id| acp::remembered_sign_in(id))
        .collect()
}

impl Said {
    /// What is kept of what the agents have said, for the ones the report names and the ones always shown.
    #[must_use]
    pub fn read(report: &Report, found: BTreeSet<String>) -> Self {
        let accounts = acp::accounts();
        let limits = ids(report, &accounts)
            .into_iter()
            .map(|id| {
                let limits = acp::reported_limits(&id);
                (id, limits)
            })
            .collect();
        Self {
            accounts,
            limits,
            found,
        }
    }
}

#[must_use]
pub fn ids(report: &Report, accounts: &BTreeMap<String, Account>) -> BTreeSet<String> {
    ALWAYS
        .iter()
        .map(|id| (*id).to_owned())
        .chain(accounts.keys().cloned())
        .chain(report.agents.iter().map(|a| a.id.clone()))
        .collect()
}

/// What stands in for an account the agent has not told of yet. `found` is the remembered sign-in.
#[must_use]
pub fn unknown_account(found: bool) -> &'static str {
    if found {
        "Signed in, as last found. Account and plan show once this agent next starts."
    } else {
        "Account not reported yet. It shows once this agent next starts."
    }
}

/// Whether the limit has started again since the agent reported it.
fn has_reset(limit: &Limit, now: u64) -> bool {
    limit.resets_at.is_some_and(|at| at <= now)
}

/// How much of the limit to draw as used; nothing once what was reported no longer holds.
#[must_use]
pub fn share(limit: &Limit, now: u64) -> Option<f64> {
    limit.used.filter(|_| !has_reset(limit, now))
}

/// What is said of a limit beside its name.
#[must_use]
pub fn state(limit: &Limit, now: u64) -> String {
    let seen = if limit.seen_at == 0 {
        String::new()
    } else {
        format!(" · as of {}", format::ago(limit.seen_at, now))
    };
    if has_reset(limit, now) {
        return format!("Reset since it was last reported{seen}");
    }
    let share = match (limit.status.as_str(), limit.used) {
        ("rejected", _) => "reached".to_owned(),
        (_, Some(used)) => format!("{:.0}% used", used * 100.0),
        ("allowed_warning", None) => "nearly reached".to_owned(),
        _ => "not near".to_owned(),
    };
    let resets = limit
        .resets_at
        .filter(|at| *at > now)
        .map_or_else(String::new, |at| {
            format!(" · resets in {}", acp::time_left(at - now))
        });
    format!("{share}{resets}{seen}")
}

#[must_use]
pub fn requests(count: u32) -> String {
    match count {
        1 => "1 request".to_owned(),
        n => format!("{} requests", format::thousands(u64::from(n))),
    }
}

/// What an agent used in the range, in one line.
#[must_use]
pub fn spent(used: &Sum) -> String {
    if used.requests == 0 {
        return "nothing".to_owned();
    }
    format!(
        "{} · {} tokens · {}",
        requests(used.requests),
        format::compact(used.processed()),
        format::cost(used)
    )
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LimitRow {
    pub name: String,
    /// How much to draw as used, 0 to 1; none once what was reported no longer holds.
    pub share: Option<f64>,
    pub state: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub name: String,
    /// `account`, `api_key`, `gateway`, `external` or `none`, once the agent has said.
    pub sign_in: Option<String>,
    /// What to say when it has not.
    pub unreported: Option<&'static str>,
    pub reported: Option<String>,
    pub spent: String,
    pub limits: Vec<LimitRow>,
}

fn card(id: String, said: &Said, used: &Sum, now: u64) -> Card {
    let account: Option<&Account> = said.accounts.get(&id);
    let limits = said.limits.get(&id).map(Vec::as_slice).unwrap_or_default();
    Card {
        name: format::agent_name(&id),
        sign_in: account.map(|a| a.kind.clone()),
        // The card shows no account or plan, so it does not promise either.
        unreported: account.is_none().then(|| {
            if said.found.contains(&id) {
                "Signed in, as last found."
            } else {
                "Sign-in not reported yet."
            }
        }),
        reported: account.map(|a| format::ago(a.seen_at, now)),
        spent: spent(used),
        limits: limits
            .iter()
            .map(|l| LimitRow {
                name: acp::limit_name(&l.kind),
                share: share(l, now),
                state: state(l, now),
            })
            .collect(),
        id,
    }
}

/// A card for each agent the report names, has told of itself, or is always shown.
#[must_use]
pub fn cards(report: &Report, said: &Said, now: u64) -> Vec<Card> {
    ids(report, &said.accounts)
        .into_iter()
        .map(|id| {
            let used = report
                .agents
                .iter()
                .find(|a| a.id == id)
                .map(|a| a.sum.clone())
                .unwrap_or_default();
            card(id, said, &used, now)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_that_has_reset_is_said_to_have_not_to_be_missing() {
        let old = Limit {
            kind: "five_hour".into(),
            status: "rejected".into(),
            resets_at: Some(900),
            used: Some(1.0),
            seen_at: 400,
        };
        assert_eq!(
            state(&old, 1000),
            "Reset since it was last reported · as of 10m ago"
        );
        assert_eq!(
            share(&old, 1000),
            None,
            "what was used before the reset is not drawn"
        );
        let current = Limit {
            resets_at: Some(1600),
            ..old
        };
        assert_eq!(
            state(&current, 1000),
            "reached · resets in 10m · as of 10m ago"
        );
        assert_eq!(share(&current, 1000), Some(1.0));
    }

    #[test]
    fn one_request_is_not_several() {
        assert_eq!(requests(1), "1 request");
        assert_eq!(requests(1200), "1,200 requests");
    }

    #[test]
    fn an_agent_found_signed_in_is_not_called_unreported() {
        assert!(unknown_account(true).starts_with("Signed in, as last found."));
        assert!(unknown_account(false).starts_with("Account not reported yet."));
    }

    #[test]
    fn a_card_says_how_an_agent_is_signed_in_but_not_who_or_on_what_plan() {
        let account = Account {
            kind: "account".into(),
            label: "Plan name".into(),
            email: Some("someone@example.com".into()),
            plan: Some("plan".into()),
            organization: Some("Org name".into()),
            seen_at: 0,
        };
        let said = Said {
            accounts: BTreeMap::from([("claude-acp".to_owned(), account)]),
            ..Said::default()
        };
        let drawn = cards(&Report::default(), &said, 10);
        assert_eq!(drawn[0].sign_in.as_deref(), Some("account"));
        let sent = serde_json::to_string(&drawn).expect("json");
        for private in ["someone@example.com", "Plan name", "Org name"] {
            assert!(!sent.contains(private), "{sent}");
        }
    }
}
