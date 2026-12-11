//! How much of the person's plan is left, where an agent says. The Claude adapter passes on Claude's rate-limit
//! events (`_meta["_claude/rateLimit"]` on a usage update): whether a limit is near or reached, when it resets,
//! and in `unifiedWindows` how much of the 5-hour and weekly windows is used. Other agents report nothing of
//! the kind over ACP.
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
    /// When the agent last said so, in seconds since 1970; 0 for one kept before this was noted.
    #[serde(default)]
    pub seen_at: u64,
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

fn parse(update: &Value) -> Vec<Limit> {
    let Some(info) = update.get("_meta").and_then(|m| m.get("_claude/rateLimit")) else {
        return Vec::new();
    };
    let short = |s: &str| s.chars().take(40).collect::<String>();
    let one = |kind: String, of: &Value| {
        let used = of.get("utilization").and_then(Value::as_f64);
        Some(Limit {
            kind,
            status: short(of.get("status")?.as_str()?),
            resets_at: of.get("resetsAt").and_then(Value::as_u64),
            used: used.filter(|u| (0.0..=1.0).contains(u)),
            seen_at: 0,
        })
    };
    let mut said: Vec<Limit> = info
        .get("unifiedWindows")
        .and_then(Value::as_object)
        .map(|windows| {
            windows
                .iter()
                .take(8)
                .filter_map(|(kind, window)| one(short(kind), window))
                .collect()
        })
        .unwrap_or_default();
    // The limit the event is about, when the windows do not already tell of it.
    let kind = info
        .get("rateLimitType")
        .and_then(Value::as_str)
        .map_or_else(|| "plan".to_owned(), short);
    if said.iter().all(|l| l.kind != kind) {
        said.extend(one(kind, info));
    }
    said
}

/// Takes in a usage update from `harness`, if it carries a limit.
pub(super) fn note(harness: &str, update: &Value) {
    let said = parse(update);
    if said.is_empty() {
        return;
    }
    let seen_at = now();
    with(|all| {
        let of = all.entry(harness.to_owned()).or_default();
        let mut changed = false;
        for limit in said {
            let limit = Limit { seen_at, ..limit };
            changed |= of.get(&limit.kind).is_none_or(|old| {
                Limit {
                    seen_at,
                    ..old.clone()
                } != limit
            });
            of.insert(limit.kind.clone(), limit);
        }
        if changed && let Err(why) = write_json_atomic(&path(), all) {
            super::conn::trace("harness", format!("couldn't save the plan limits: {why}"));
        }
    });
}

/// Replaces what is kept of `harness`'s limits with `limits`, read from the provider itself rather than said by the
/// agent in a turn. Each keeps its own `seen_at`.
pub fn record_limits(harness: &str, limits: Vec<Limit>) {
    if limits.is_empty() {
        return;
    }
    with(|all| {
        let of: BTreeMap<String, Limit> = limits.into_iter().map(|l| (l.kind.clone(), l)).collect();
        if all.get(harness) == Some(&of) {
            return;
        }
        all.insert(harness.to_owned(), of);
        if let Err(why) = write_json_atomic(&path(), all) {
            super::conn::trace("harness", format!("couldn't save the plan limits: {why}"));
        }
    });
}

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Every limit the agent has reported, the ones that have reset since included.
#[must_use]
pub fn reported_limits(harness: &str) -> Vec<Limit> {
    with(|all| {
        all.get(harness)
            .map_or_else(Vec::new, |of| of.values().cloned().collect())
    })
}

/// The agent's limits that haven't reset since it reported them.
#[must_use]
pub fn limits(harness: &str) -> Vec<Limit> {
    let now = now();
    let mut said = reported_limits(harness);
    said.retain(|l| l.resets_at.is_none_or(|at| at > now));
    said
}

/// "5-hour limit" for `five_hour`, and so on.
#[must_use]
pub fn limit_name(kind: &str) -> String {
    match kind {
        "five_hour" => "5-hour limit".to_owned(),
        "seven_day" => "Weekly limit".to_owned(),
        "seven_day_opus" => "Weekly Opus limit".to_owned(),
        "seven_day_sonnet" => "Weekly Sonnet limit".to_owned(),
        "overage" => "Extra usage".to_owned(),
        other => {
            let mut said = format!("{} limit", other.replace('_', " "));
            if let Some(first) = said.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            said
        }
    }
}

/// "2h 10m", "3d 4h".
#[must_use]
pub fn time_left(seconds: u64) -> String {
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
        .map_or_else(String::new, |at| {
            format!(", resets in {}", time_left(at - now))
        });
    format!("{}: {state}{resets}", limit_name(&limit.kind))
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
        let limit = parse(&update).into_iter().next().unwrap_or_default();
        assert_eq!(
            describe(&limit, 1000),
            "5-hour limit: 38% left, resets in 2h 00m"
        );
        let quiet = Limit {
            used: None,
            status: "allowed".into(),
            resets_at: Some(1000 + 90_000),
            kind: "seven_day".into(),
            ..Limit::default()
        };
        assert_eq!(
            describe(&quiet, 1000),
            "Weekly limit: not near, resets in 1d 1h"
        );
        assert_eq!(limit_name("overage"), "Extra usage");
        assert_eq!(limit_name("monthly_extra"), "Monthly extra limit");
        let out = Limit {
            status: "rejected".into(),
            ..limit
        };
        assert!(describe(&out, 1000).starts_with("5-hour limit: reached"));
    }

    #[test]
    fn an_update_without_a_limit_or_with_a_strange_share_is_handled() {
        assert!(parse(&json!({"used": 1, "size": 2})).is_empty());
        let odd =
            json!({"_meta": {"_claude/rateLimit": {"status": "allowed", "utilization": 62.0}}});
        assert!(matches!(&parse(&odd)[..], [l] if l.used.is_none() && l.kind == "plan"));
    }

    /// A frame as the Claude adapter sent it on 3 December 2026: both windows, each with its own share.
    #[test]
    fn both_of_claudes_windows_are_read_with_how_much_of_each_is_used() {
        let update = json!({"sessionUpdate": "usage_update", "used": 55545, "size": 1_000_000, "_meta": {"_claude/rateLimit":
            {"status": "allowed", "resetsAt": 9000, "rateLimitType": "five_hour", "overageStatus": "rejected",
             "unifiedWindows": {"five_hour": {"utilization": 0.77, "resetsAt": 9000, "status": "allowed"},
                                "seven_day": {"utilization": 0.41, "resetsAt": 90000, "status": "allowed"}}}}});
        let said: Vec<String> = parse(&update).iter().map(|l| describe(l, 1800)).collect();
        assert_eq!(
            said,
            [
                "5-hour limit: 23% left, resets in 2h 00m",
                "Weekly limit: 59% left, resets in 1d 0h"
            ]
        );
    }
}
