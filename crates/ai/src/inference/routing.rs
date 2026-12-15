//! Cost-aware routing (beta): background work goes to a cheap "quick" model.
//!
//! Most of what an agent app asks a model for isn't the answer you read: it
//! summarises old turns, tidies memory, decides who should reply, runs a
//! teammate's routine, explores files. A small model does those well and
//! costs a fraction. With routing on and a quick model chosen
//! (`routing: { enabled, quick }` in settings), those calls use it; the chat
//! reply, planning and everything user-facing stay on the model the user
//! picked. Off by default; anything missing or unusable falls back to the
//! model the caller already had, so it can only ever be a no-op.

use serde::Serialize;

use super::difficulty::{Difficulty, Verdict};
use super::usage_store::DayUsage;
use crate::host::ModelRef;

/// Why a model is being asked, for the copy and for tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Compaction summaries, hand-off notes, memory upkeep, reranking.
    Background,
    /// A teammate's scheduled routine or proactive check-in.
    Routine,
    /// A read-only subagent that looks around and reports.
    Explore,
}

/// What reads a request to say how hard it is, and whether it meets one of the person's conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sorter {
    /// The written rules: words, length, files, code. Nothing leaves the machine.
    #[default]
    Rules,
    /// Laya, a small model on this machine, when installed; else the rules.
    Laya,
    /// Jev, a hosted model, when there is a key; else the rules. The request is sent to it.
    Jev,
}

impl Sorter {
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "rules" => Some(Self::Rules),
            "laya" => Some(Self::Laya),
            "jev" => Some(Self::Jev),
            _ => None,
        }
    }
}

/// How much a model thinks before answering, as the router sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Off,
    Low,
    Medium,
    High,
}

impl Effort {
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            _ => None,
        }
    }
}

/// A condition the person wrote, and the model a request meeting it goes to. Nothing here is preset.
#[derive(Debug, Clone)]
pub struct Custom {
    /// In their words: phrases separated by commas, "or", or new lines ("debugging, a stack trace, fix a crash").
    pub when: String,
    pub model: ModelRef,
    /// The thinking a request meeting it gets; `None` leaves it to automatic reasoning or the person's own.
    pub thinking: Option<Effort>,
}

/// At most this many conditions, each at most this long.
pub const MOST_CUSTOM: usize = 20;
pub const LONGEST_CONDITION: usize = 300;

/// The routing setting.
#[derive(Debug, Clone, Default)]
pub struct Config {
    pub enabled: bool,
    pub quick: Option<ModelRef>,
    /// Match the model to how hard the task is (`tiers`), not just its role.
    pub auto: bool,
    /// Easy, medium and hard, each optional.
    pub tiers: [Option<ModelRef>; 3],
    pub sorter: Sorter,
    /// The person's own conditions, tried in order before the tiers.
    pub custom: Vec<Custom>,
    /// Sets each message's thinking: more for critical work, less for trying things out.
    pub auto_thinking: bool,
}

fn model_from_value(v: &serde_json::Value) -> Option<ModelRef> {
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(str::to_string);
    let n = |k: &str| v.get(k).and_then(|x| x.as_u64()).map(|x| x as u32);
    Some(ModelRef {
        id: s("id")?,
        name: s("name").unwrap_or_default(),
        api: s("api")?,
        provider: s("provider")?,
        base_url: s("baseUrl"),
        reasoning: false,
        max_tokens: n("maxTokens").unwrap_or(8192),
        context_window: n("contextWindow").unwrap_or(128_000),
    })
}

/// Parse `routing` from settings; absent or malformed is "off".
pub fn parse_config(v: Option<&serde_json::Value>) -> Config {
    let Some(v) = v else {
        return Config {
            enabled: false,
            quick: None,
            auto: false,
            tiers: [None, None, None],
            sorter: Sorter::Rules,
            custom: Vec::new(),
            auto_thinking: false,
        };
    };
    let tier = |k: &str| v.pointer(&format!("/tiers/{k}")).and_then(model_from_value);
    Config {
        enabled: v.get("enabled").and_then(|e| e.as_bool()).unwrap_or(false),
        quick: v.get("quick").and_then(model_from_value),
        auto: v.get("auto").and_then(|e| e.as_bool()).unwrap_or(false),
        tiers: [tier("easy"), tier("medium"), tier("hard")],
        sorter: v
            .get("sorter")
            .and_then(|x| x.as_str())
            .and_then(Sorter::parse)
            .unwrap_or_default(),
        custom: v
            .get("custom")
            .and_then(|x| x.as_array())
            .map(|list| {
                list.iter()
                    .take(MOST_CUSTOM)
                    .filter_map(|c| {
                        let when: String = c
                            .get("when")?
                            .as_str()?
                            .trim()
                            .chars()
                            .take(LONGEST_CONDITION)
                            .collect();
                        (!when.is_empty()).then_some(Custom {
                            when,
                            model: c.get("model").and_then(model_from_value)?,
                            thinking: c
                                .get("thinking")
                                .and_then(|t| t.as_str())
                                .and_then(Effort::parse),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        auto_thinking: v
            .get("autoThinking")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
    }
}

fn model_to_value(m: &ModelRef) -> serde_json::Value {
    serde_json::json!({
        "id": m.id, "name": m.name, "api": m.api, "provider": m.provider, "baseUrl": m.base_url,
        "maxTokens": m.max_tokens, "contextWindow": m.context_window,
    })
}

/// Write the routing setting, leaving the rest of settings as it is.
fn config_value(cfg: &Config) -> serde_json::Value {
    let tier = |m: &Option<ModelRef>| m.as_ref().map(model_to_value);
    serde_json::json!({
        "enabled": cfg.enabled,
        "auto": cfg.auto,
        "quick": tier(&cfg.quick),
        "tiers": { "easy": tier(&cfg.tiers[0]), "medium": tier(&cfg.tiers[1]), "hard": tier(&cfg.tiers[2]) },
        "sorter": cfg.sorter,
        "custom": cfg.custom.iter().map(|c| serde_json::json!({"when": c.when, "model": model_to_value(&c.model), "thinking": c.thinking})).collect::<Vec<_>>(),
        "autoThinking": cfg.auto_thinking,
    })
}

pub async fn save_config(cfg: &Config) -> Result<(), String> {
    let value = config_value(cfg);
    crate::host::update_settings(move |settings| {
        if let Some(object) = settings.as_object_mut() {
            object.insert("routing".to_owned(), value);
        }
    })
    .await
}

/// Reads the routing setting, lets `change` edit it, and writes it back, all under the settings lock, so two quick
/// changes never undo each other. `change`'s error leaves the file as it was.
pub async fn update_config(
    change: impl FnOnce(&mut Config) -> Result<(), String> + Send,
) -> Result<(), String> {
    let mut failed = None;
    crate::host::update_settings(|settings| {
        let mut cfg = parse_config(settings.get("routing"));
        match change(&mut cfg) {
            Ok(()) => {
                if let Some(object) = settings.as_object_mut() {
                    object.insert("routing".to_owned(), config_value(&cfg));
                }
            }
            Err(why) => failed = Some(why),
        }
    })
    .await?;
    failed.map_or(Ok(()), Err)
}

/// The model for a task of this difficulty, with no I/O. A level without its
/// own model uses the nearest configured one that is not smaller than it
/// (a hard task is never handed a smaller model than the tiers offer for it),
/// then the quick model for easy work, then what the caller had.
pub fn choose_tier(
    cfg: &Config,
    level: Difficulty,
    default: &ModelRef,
    keyed: impl Fn(&ModelRef) -> bool,
) -> ModelRef {
    if !cfg.enabled || !cfg.auto {
        return default.clone();
    }
    let at = level as usize;
    // This level first, then the larger ones; easy work tries the quick model
    // right after its own tier.
    let mut order: Vec<&ModelRef> = Vec::new();
    if level == Difficulty::Easy {
        order.extend(cfg.tiers[0].as_ref());
        order.extend(cfg.quick.as_ref());
        order.extend(cfg.tiers[1..].iter().flatten());
    } else {
        order.extend(cfg.tiers[at..].iter().flatten());
    }
    order
        .into_iter()
        .find(|m| keyed(m))
        .cloned()
        .unwrap_or_else(|| default.clone())
}

/// The routing decision, with no I/O: the quick model when routing is on,
/// one is set and its provider has a key; otherwise what the caller had.
pub fn choose(cfg: &Config, default: &ModelRef, quick_has_key: bool) -> ModelRef {
    match (&cfg.quick, cfg.enabled, quick_has_key) {
        (Some(q), true, true) => q.clone(),
        _ => default.clone(),
    }
}

/// Whether a model of `provider` can be called: a saved key, a key in the environment, or a local model.
pub async fn provider_has_key(provider: &str) -> bool {
    provider == "local"
        || provider == "demo"
        || crate::host::stored_api_key(provider).is_some()
        || crate::ai::env_api_keys::get_env_api_key(provider, None).is_some()
}

/// The model to use for `role`, given the one the caller would have used.
pub async fn route(_role: Role, default: &ModelRef) -> ModelRef {
    let settings = crate::host::read_settings_json().await;
    let cfg = parse_config(settings.get("routing"));
    // "Auto" is not a model a request can be sent to. Outside a turn (memory
    // upkeep, summaries) it means the cheapest configured one.
    if is_router(default) {
        let cheapest = cfg
            .quick
            .clone()
            .or_else(|| cfg.tiers.iter().flatten().next().cloned());
        return cheapest.unwrap_or_else(|| default.clone());
    }
    if !cfg.enabled {
        return default.clone();
    }
    let Some(quick) = cfg.quick.as_ref() else {
        return default.clone();
    };
    let keyed = provider_has_key(&quick.provider).await;
    choose(&cfg, default, keyed)
}

/// The id of the virtual "Auto" model in the chat's model picker.
pub const ROUTER_ID: &str = "viv-auto";
pub const ROUTER_PROVIDER: &str = "router";

/// Whether the selected model is the router rather than a real model.
pub fn is_router(m: &ModelRef) -> bool {
    m.provider == ROUTER_PROVIDER && m.id == ROUTER_ID
}

/// For a turn on the router: read the request, and pick the model for it.
/// With no request text (a continued run) the strongest configured model is
/// used. Errors say what to set up, in words the user can act on.
pub async fn resolve_router(text: &str) -> Result<(ModelRef, Option<Verdict>), String> {
    let settings = crate::host::read_settings_json().await;
    let mut cfg = parse_config(settings.get("routing"));
    // The user picked the router as the model: that is the switch.
    cfg.enabled = true;
    cfg.auto = true;
    // The strongest configured model is the fallback, never a weaker one.
    let strongest = cfg.tiers[2]
        .clone()
        .or_else(|| cfg.tiers[1].clone())
        .or_else(|| cfg.tiers[0].clone())
        .or_else(|| cfg.quick.clone());
    let Some(default) = strongest else {
        return Err("The cost-aware router has no models yet. Set Easy, Medium and Hard models in Settings, Providers, Cost-aware routing, then send again.".to_string());
    };
    if text.trim().is_empty() {
        return Ok((default, None));
    }
    let verdict = super::difficulty::classify(text, cfg.sorter).await;
    let mut keyed = std::collections::HashMap::new();
    for m in cfg.tiers.iter().flatten().chain(cfg.quick.iter()) {
        if !keyed.contains_key(&m.provider) {
            keyed.insert(m.provider.clone(), provider_has_key(&m.provider).await);
        }
    }
    let model = choose_tier(&cfg, verdict.level, &default, |m| {
        keyed.get(&m.provider).copied().unwrap_or(false)
    });
    Ok((model, Some(verdict)))
}

/// Whether a subagent's tool list is read-only: it can look and report but
/// not change anything or run commands. Such work suits a quick model.
/// `tool_is_read_only` is the tool registry's answer for one tool name.
pub fn is_read_only(
    allowed_tools: Option<&[String]>,
    tool_is_read_only: impl Fn(&str) -> bool,
) -> bool {
    match allowed_tools {
        // `None` is full tool access.
        None => false,
        Some(list) => !list.is_empty() && list.iter().all(|t| tool_is_read_only(t)),
    }
}

// ── The savings meter ───────────────────────────────────────────────────────

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Savings {
    pub input: u64,
    pub output: u64,
    pub requests: u32,
    /// What it actually cost on the quick model; `None` when unpriced.
    pub actual_usd: Option<f64>,
    /// What the same tokens would cost on the chat model; `None` when unpriced.
    pub would_usd: Option<f64>,
    /// `would - actual`, only when both are known.
    pub saved_usd: Option<f64>,
}

/// What routing saved: the quick model's recorded usage, priced at the chat
/// model's rate. Unpriced on either side means no dollar claim.
pub fn savings(quick: &DayUsage, would_usd: Option<f64>) -> Savings {
    let actual = if quick.has_unknown_cost {
        None
    } else {
        Some(quick.cost)
    };
    let saved = match (actual, would_usd) {
        (Some(a), Some(w)) => Some((w - a).max(0.0)),
        _ => None,
    };
    Savings {
        input: quick.input,
        output: quick.output,
        requests: quick.requests,
        actual_usd: actual,
        would_usd,
        saved_usd: saved,
    }
}

#[cfg(test)]
#[path = "routing_tests.rs"]
mod tests;
