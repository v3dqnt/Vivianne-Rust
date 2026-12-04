//! Holding the agent to the thread's mode. Vivianne's Plan and Ask work by answering what the agent asks, and an
//! agent in a mode of its own that never asks (Claude starts in "auto", Codex in "agent") changes files without
//! a word. So before every prompt the agent is put in the mode that matches, through the options its session
//! offers. Auto never raises an agent to its unrestricted mode.

use std::time::Duration;

use serde_json::{Value, json};

use super::conn::{Conn, RpcError, trace};
use super::info::{apply_session_info, option_key, trimmed};
use super::registry::Harness;

const SET_LIMIT: Duration = Duration::from_secs(30);

/// Agents known to offer a mode that asks: one of these without it is a change Vivianne doesn't understand.
const MUST_HOLD: [&str; 2] = ["claude-acp", "codex-acp"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Want {
    Plan,
    Ask,
    Auto,
}

impl Want {
    pub fn of(plan_mode: bool, bypass: bool) -> Self {
        match (plan_mode, bypass) {
            (true, _) => Self::Plan,
            (false, true) => Self::Auto,
            (false, false) => Self::Ask,
        }
    }
}

/// Sets one option of the session. v2 also wants the kind of value.
pub(super) async fn set_option(
    conn: &Conn,
    session: &str,
    key: &str,
    value: &str,
) -> Result<(), RpcError> {
    let mut params = json!({ "sessionId": session, "configId": key, "value": value });
    if conn.speaks_v2() {
        params["type"] = json!("id");
    }
    let answer = conn
        .request("session/set_config_option", params, Some(SET_LIMIT))
        .await?;
    let mut info = conn
        .info
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if answer.get("configOptions").is_some() {
        apply_session_info(&mut info, "config_option_update", &answer);
    } else if let Some(option) = info
        .config_options
        .iter_mut()
        .find(|o| option_key(o) == Some(key))
    {
        option["currentValue"] = json!(value);
    }
    Ok(())
}

fn offers(option: &Value, value: &str) -> bool {
    option
        .get("options")
        .and_then(Value::as_array)
        .is_some_and(|list| list.iter().any(|o| trimmed(o.get("value")) == Some(value)))
}

/// The value `option` should have for `want`; `None` leaves it as it is. `before` is what it was before Vivianne
/// first changed it.
fn target(category: &str, want: Want, option: &Value, before: Option<&str>) -> Option<String> {
    let first = |values: &[&str]| {
        values
            .iter()
            .find(|v| offers(option, v))
            .map(|v| (*v).to_owned())
    };
    match (category, want) {
        ("mode", Want::Plan) => first(&["plan", "read-only", "default"]),
        ("mode", Want::Ask) => first(&["default", "read-only"]),
        ("collaboration_mode", Want::Plan) => first(&["plan"]),
        // Back to the agent's own; one still planning from an earlier run is let out.
        (_, Want::Auto | Want::Ask) => before.map(str::to_owned).or_else(|| {
            (trimmed(option.get("currentValue")) == Some("plan"))
                .then(|| first(&["auto", "agent", "default"]))
                .flatten()
        }),
        _ => None,
    }
}

/// Puts the session in the mode the thread is in. An `Err` means the prompt must not be sent.
pub(super) async fn hold(
    conn: &Conn,
    harness: &Harness,
    session: &str,
    want: Want,
) -> Result<(), String> {
    let options = conn
        .info
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .config_options
        .clone();
    let mut held = false;
    for option in &options {
        let (Some(category), Some(key)) = (trimmed(option.get("category")), option_key(option))
        else {
            continue;
        };
        if category != "mode" && category != "collaboration_mode" {
            continue;
        }
        let before = conn
            .modes_before
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&(session.to_owned(), key.to_owned()))
            .cloned();
        let Some(value) = target(category, want, option, before.as_deref()) else {
            continue;
        };
        held |= category == "mode";
        let Some(now) = trimmed(option.get("currentValue")) else {
            continue;
        };
        if now == value {
            continue;
        }
        set_option(conn, session, key, &value).await.map_err(|e| {
            format!(
                "{} couldn't be put in the mode this thread is in, so nothing was sent to it: {e}",
                harness.name
            )
        })?;
        conn.modes_before
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .entry((session.to_owned(), key.to_owned()))
            .or_insert_with(|| now.to_owned());
    }
    if !held && want != Want::Auto {
        if MUST_HOLD.contains(&harness.id.as_str()) {
            return Err(format!(
                "{} offers no mode that asks before changing things, so nothing was sent to it. Switch this thread to Auto to use it anyway.",
                harness.name
            ));
        }
        trace(
            &harness.name,
            "it offers no mode Vivianne can set: only what it asks about can be refused",
        );
    }
    Ok(())
}
