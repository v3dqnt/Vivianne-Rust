//! How much of the person's plan is left, where an agent says. The Claude adapter passes on Claude's rate-limit
//! events (`_meta["_claude/rateLimit"]` on a usage update): whether the limit is near or reached and when it
//! resets; how much of it is used comes mostly near the end. Other agents report nothing of the kind over ACP.
//! The latest of each is kept in `~/.viv/acp-limits.json`, so it shows before the next turn.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use vivianne_ai::paths::{viv_home_path, write_json_atomic};

/// One of the plan's limits.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Limit {
    /// `five_hour`, `seven_day`, ...
    pub kind: String,
    /// `allowed`, `allowed_warning` or `rejected`.
    pub status: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub resets_at: Option<u64>,
    /// The share used, 0 to 1.
    #[serde(default)]
    pub used: Option<f64>,
}

type All = HashMap<String, BTreeMap<String, Limit>>;

static KEPT: Mutex<Option<All>> = Mutex::new(None);

fn path() -> std::path::PathBuf {
    viv_home_path(&["acp-limits.json"])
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

/// Reads the kept limits now, so that a view asking later waits on no file.
pub(super) fn warm() {
    with(|_| ());
}

fn parse(update: &Value) -> Option<Limit> {
    let info = update.get("_meta")?.get("_claude/rateLimit")?;
    let short = |key: &str| {
        info.get(key)
            .and_then(Value::as_str)
            .map(|s| s.chars().take(40).collect::<String>())
    };
    let used = info.get("utilization").and_then(Value::as_f64);
    Some(Limit {
        kind: short("rateLimitType").unwrap_or_else(|| "plan".to_owned()),
        status: short("status")?,
        resets_at: info.get("resetsAt").and_then(Value::as_u64),
        used: used.filter(|u| (0.0..=1.0).contains(u)),
    })
}

/// Takes in a usage update from `harness`, if it carries a limit.
pub(super) fn note(harness: &str, update: &Value) {
    let Some(limit) = parse(update) else { return };
    with(|all| {
        let of = all.entry(harness.to_owned()).or_default();
        if of.get(&limit.kind) != Some(&limit) {
            of.insert(limit.kind.clone(), limit);
            if let Err(why) = write_json_atomic(&path(), all) {
                super::conn::trace("harness", format!("couldn't save the plan limits: {why}"));
            }
        }
    });
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The agent's limits that haven't reset since it reported them.
#[must_use]
pub fn limits(harness: &str) -> Vec<Limit> {
    let now = now();
    with(|all| {
        all.get(harness).map_or_else(Vec::new, |of| {
            of.values()
                .filter(|l| l.resets_at.is_none_or(|at| at > now))
                .cloned()
                .collect()
        })
    })
}

fn name(kind: &str) -> String {
    match kind {
        "five_hour" => "5-hour limit".to_owned(),
        "seven_day" => "weekly limit".to_owned(),
        "seven_day_opus" => "weekly Opus limit".to_owned(),
        "seven_day_sonnet" => "weekly Sonnet limit".to_owned(),
        "overage" => "extra usage".to_owned(),
        other => format!("{} limit", other.replace('_', " ")),
    }
}

fn wait(seconds: u64) -> String {
    let minutes = seconds.div_ceil(60);
    match (minutes / 1440, minutes % 1440 / 60, minutes % 60) {
        (0, 0, m) => format!("{m}m"),
        (0, h, m) => format!("{h}h {m:02}m"),
        (d, h, _) => format!("{d}d {h}h"),
    }
}

/// "5-hour limit: 38% left, resets in 2h 10m".
#[must_use]
pub fn describe(limit: &Limit, now: u64) -> String {
    let state = match (limit.status.as_str(), limit.used) {
        ("rejected", _) => "reached".to_owned(),
        (_, Some(used)) => format!("{:.0}% left", (1.0 - used) * 100.0),
        ("allowed_warning", None) => "nearly reached".to_owned(),
        _ => "not near".to_owned(),
    };
    let resets = limit
        .resets_at
        .filter(|at| *at > now)
        .map_or_else(String::new, |at| format!(", resets in {}", wait(at - now)));
    format!("{}: {state}{resets}", name(&limit.kind))
}

/// Every current limit of the agent in one line; `None` when it has reported none.
#[must_use]
pub fn limit_line(harness: &str) -> Option<String> {
    let now = now();
    let said: Vec<String> = limits(harness).iter().map(|l| describe(l, now)).collect();
    (!said.is_empty()).then(|| said.join(" · "))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_claude_rate_limit_is_read_and_said_plainly() {
        let update = json!({"sessionUpdate": "usage_update", "_meta": {"_claude/rateLimit":
            {"status": "allowed_warning", "rateLimitType": "five_hour", "resetsAt": 8200, "utilization": 0.62}}});
        let limit = parse(&update).unwrap_or_default();
        assert_eq!(describe(&limit, 1000), "5-hour limit: 38% left, resets in 2h 00m");
        let quiet = Limit {
            used: None,
            status: "allowed".into(),
            resets_at: Some(1000 + 90_000),
            kind: "seven_day".into(),
        };
        assert_eq!(describe(&quiet, 1000), "weekly limit: not near, resets in 1d 1h");
        let out = Limit {
            status: "rejected".into(),
            ..limit
        };
        assert!(describe(&out, 1000).starts_with("5-hour limit: reached"));
    }

    #[test]
    fn an_update_without_a_limit_or_with_a_strange_share_is_handled() {
        assert!(parse(&json!({"used": 1, "size": 2})).is_none());
        let odd = json!({"_meta": {"_claude/rateLimit": {"status": "allowed", "utilization": 62.0}}});
        assert!(parse(&odd).is_some_and(|l| l.used.is_none() && l.kind == "plan"));
    }
}
