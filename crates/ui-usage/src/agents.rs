//! A card for each coding agent: who it is signed in as, its plan, what is left of its limits, and what it used in
//! the range. Everything here is what the agent itself last said; opening the page starts none of them.

use std::collections::{BTreeMap, BTreeSet};

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Div, FontWeight, Styled, div, px};
use vivianne_providers::acp::{self, Account, Limit};

use crate::format;
use crate::parts::{bar, card, line, note};
use crate::report::{History, Report, Sum};
use crate::theme::{self, color};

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
    let report = crate::report::build(history, None, |_, _, _| None);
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

fn ids(report: &Report, accounts: &BTreeMap<String, Account>) -> BTreeSet<String> {
    ALWAYS
        .iter()
        .map(|id| (*id).to_owned())
        .chain(accounts.keys().cloned())
        .chain(report.agents.iter().map(|a| a.id.clone()))
        .collect()
}

/// What stands in for an account the agent has not told of yet. `found` is the remembered sign-in.
fn unknown_account(found: bool) -> &'static str {
    if found {
        "Signed in, as last found. Account and plan show once this agent next starts."
    } else {
        "Account not reported yet. It shows once this agent next starts."
    }
}

fn signed_in(card: Div, found: bool, account: Option<&Account>, now: u64) -> Div {
    let Some(account) = account else {
        return card.child(note(unknown_account(found)));
    };
    if account.kind == "none" {
        return card.child(note("Not signed in, as last reported."));
    }
    let who = account
        .email
        .clone()
        .unwrap_or_else(|| account.label.clone());
    card.child(line("Signed in as", who))
        .child(line("Plan", account.label.clone()))
        .when_some(account.organization.clone(), |card, organization| {
            card.child(line("Organization", organization))
        })
        .child(line("Reported", format::ago(account.seen_at, now)))
}

/// Whether the limit has started again since the agent reported it.
fn has_reset(limit: &Limit, now: u64) -> bool {
    limit.resets_at.is_some_and(|at| at <= now)
}

/// How much of the limit to draw as used; nothing once what was reported no longer holds.
fn share(limit: &Limit, now: u64) -> Option<f64> {
    limit.used.filter(|_| !has_reset(limit, now))
}

/// What is said of a limit beside its name.
fn state(limit: &Limit, now: u64) -> String {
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

fn limit(limit: &Limit, now: u64) -> Div {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_size(theme::rem(theme::TEXT_SM))
                .text_color(color(theme::palette().ink))
                .child(acp::limit_name(&limit.kind)),
        )
        .when_some(share(limit, now), |it, used| it.child(bar(used as f32)))
        .child(note(state(limit, now)))
}

fn requests(count: u32) -> String {
    match count {
        1 => "1 request".to_owned(),
        n => format!("{} requests", format::thousands(u64::from(n))),
    }
}

fn one(id: &str, said: &Said, used: &Sum, now: u64) -> Div {
    let name = format::agent_name(id);
    let head = h_flex()
        .items_center()
        .gap_2()
        .child(crate::brand::tile(id, &name, 22.0))
        .child(
            div()
                .flex_1()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color(theme::palette().ink))
                .child(name.clone()),
        );
    let spent = if used.requests == 0 {
        "nothing".to_owned()
    } else {
        format!(
            "{} · {} tokens · {}",
            requests(used.requests),
            format::compact(used.processed()),
            format::cost(used)
        )
    };
    let body = signed_in(
        card().flex_1().min_w(px(340.0)).child(head),
        said.found.contains(id),
        said.accounts.get(id),
        now,
    )
    .child(line("In this range", spent));
    let limits = said.limits.get(id).map(Vec::as_slice).unwrap_or_default();
    let body = if limits.is_empty() {
        body.child(note("Session limits: none reported by this agent."))
    } else {
        body.children(limits.iter().map(|l| limit(l, now)))
    };
    body.child(note("Limit resets left: this agent does not report them to Vivianne."))
}

pub fn cards(report: &Report, said: &Said, now: u64) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(12.0))
        .children(ids(report, &said.accounts).into_iter().map(|id| {
            let used = report
                .agents
                .iter()
                .find(|a| a.id == id)
                .map(|a| a.sum.clone())
                .unwrap_or_default();
            one(&id, said, &used, now)
        }))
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
        assert_eq!(state(&old, 1000), "Reset since it was last reported · as of 10m ago");
        assert_eq!(share(&old, 1000), None, "what was used before the reset is not drawn");
        let current = Limit {
            resets_at: Some(1600),
            ..old
        };
        assert_eq!(state(&current, 1000), "reached · resets in 10m · as of 10m ago");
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
}
