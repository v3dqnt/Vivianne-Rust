//! A card for each coding agent: who it is signed in as, its plan, what is left of its limits, and what it used in
//! the range. Everything here is what the agent itself last said; opening the page starts none of them.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{Div, FontWeight, Styled, div, px};
use vivianne_providers::acp::{self, Account, Limit};
use vivianne_ui_base::usage::agents::{ids, share, spent, state, unknown_account};
pub use vivianne_ui_base::usage::agents::Said;
use vivianne_ui_base::usage::format;
use vivianne_ui_base::usage::report::{Report, Sum};

use crate::parts::{bar, card, line, note};
use crate::theme::{self, color};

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
    let body = signed_in(
        card().flex_1().min_w(px(340.0)).child(head),
        said.found.contains(id),
        said.accounts.get(id),
        now,
    )
    .child(line("In this range", spent(used)));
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
