//! Pick a provider and model: from the old Vivianne's saved choices and keys, or from environment
//! variables when set. Temporary: the Settings page replaces it.
//!
//! Keys, first found wins: the ones the old app saved (the OS keychain, then `~/.viv/agent/auth.json`),
//! then the usual variables (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, `GEMINI_API_KEY`...;
//! `AI_GATEWAY_API_KEY` for the Vercel AI Gateway, `VIV_GATEWAY_URL` to point it elsewhere).
//!
//! Model and provider:
//! - `VIV_MODEL` (with `VIV_PROVIDER`, any provider id of the old registry or `vercel`) wins when set.
//!   Without `VIV_PROVIDER` the first of `anthropic`, `vercel`, `openai`, `google` that has a key is used.
//! - Otherwise the old app's `~/.viv/agent/settings.json`: the last model used, then the default model,
//!   whichever has a key. `VIV_PROVIDER` alone narrows that to one provider.
//! - With nothing picked and a Sarvam key saved, `sarvam-105b`.
//! - `OPENAI_BASE_URL` with provider `openai` talks to a local OpenAI-compatible server
//!   (Ollama, llama.cpp) over chat completions; its key is optional.
//! - `VIV_SARVAM_URL` points provider `sarvam` at another address, for tests against a stand-in.

use std::sync::Arc;

use serde_json::Value;
use vivianne_ai::ai::env_api_keys::get_env_api_key;
use vivianne_ai::ai::provider_registry::provider_spec;
use vivianne_ai::host::{settings_blocking, stored_api_key};

use crate::Provider;
use crate::ai_provider::AiProvider;

const DEFAULT_CHOICES: [&str; 4] = ["anthropic", "vercel", "openai", "google"];

/// The registry's id for an OpenAI-compatible server at a custom address.
const LOCAL_PROVIDER: &str = "local";

/// A provider and one of its models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub provider: String,
    pub model: String,
}

pub fn model() -> Result<String, String> {
    selection().map(|s| s.model)
}

pub fn provider() -> Result<Arc<dyn Provider>, String> {
    provider_for(&selection()?.provider)
}

/// The provider with this id, using the saved or environment key for it.
pub fn provider_for(id: &str) -> Result<Arc<dyn Provider>, String> {
    if id == "openai"
        && let Ok(base) = std::env::var("OPENAI_BASE_URL")
    {
        return Ok(Arc::new(AiProvider::new(
            LOCAL_PROVIDER,
            Some(base),
            key_for("openai"),
        )));
    }
    let key = key_for(id).ok_or_else(|| {
        format!("no API key for `{id}`; save one in Vivianne or set its variable")
    })?;
    let base = match id {
        "vercel" => std::env::var("VIV_GATEWAY_URL").ok(),
        "sarvam" => std::env::var("VIV_SARVAM_URL").ok(),
        _ => None,
    };
    Ok(Arc::new(AiProvider::new(id, base, Some(key))))
}

/// The provider and model to use now.
pub fn selection() -> Result<Selection, String> {
    let wanted = std::env::var("VIV_PROVIDER").ok();
    if let Ok(model) = std::env::var("VIV_MODEL") {
        let provider = wanted
            .or_else(first_provider_with_key)
            .ok_or_else(missing_provider)?;
        return Ok(Selection { provider, model });
    }
    from_settings(&settings_blocking(), wanted.as_deref())
        .or_else(|| crate::auto::automatic(wanted.as_deref()))
        // Only for before any list of models has been fetched.
        .or_else(|| unpicked(wanted.as_deref(), is_usable))
        .ok_or_else(|| {
            "there is no model to answer with; add a key under Settings, Providers".to_owned()
        })
}

/// The models to fall back to, in order, from the old app's settings (`fallbackModel`, then the
/// `fallbackModels` list). Entries whose provider has no key are left out.
#[must_use]
pub fn fallbacks() -> Vec<Selection> {
    fallbacks_from(&settings_blocking())
        .into_iter()
        .filter(|s| is_usable(&s.provider))
        .collect()
}

/// Whether passing failures are retried (`autoRetryEnabled`, on unless the user turned it off).
#[allow(clippy::must_use_candidate)]
pub fn auto_retry() -> bool {
    auto_retry_in(&settings_blocking())
}

/// [`auto_retry`] read from the given settings.
#[must_use]
pub fn auto_retry_in(settings: &Value) -> bool {
    settings
        .get("autoRetryEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Turns retrying on or off in the settings (`autoRetryEnabled`).
pub fn set_auto_retry_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("autoRetryEnabled".to_owned(), Value::Bool(on));
    }
}

/// Whether the watch nudges the agent (`watchEnabled`, on unless the user turned it off).
#[must_use]
pub fn watch_in(settings: &Value) -> bool {
    settings
        .get("watchEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Turns the watch on or off (`watchEnabled`).
pub fn set_watch_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("watchEnabled".to_owned(), Value::Bool(on));
    }
}

/// Whether the profiler sorts requests, trims tools and adds guidance (`profilerEnabled`, a beta: off
/// unless turned on).
#[must_use]
pub fn profiler_in(settings: &Value) -> bool {
    settings
        .get("profilerEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Whether the profiler also gives general advice (`profilerAdvice`, off unless turned on).
#[must_use]
pub fn profiler_advice_in(settings: &Value) -> bool {
    settings
        .get("profilerAdvice")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Turns the profiler on or off (`profilerEnabled`).
pub fn set_profiler_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("profilerEnabled".to_owned(), Value::Bool(on));
    }
}

/// Whether the watch keeps its judgements as training data (`watchLedger`, off unless the user turned it on).
#[must_use]
pub fn watch_ledger_in(settings: &Value) -> bool {
    settings
        .get("watchLedger")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Turns keeping the watch's judgements on or off (`watchLedger`).
pub fn set_watch_ledger_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("watchLedger".to_owned(), Value::Bool(on));
    }
}

/// Whether tools tune themselves from recorded failures (`toolTuningEnabled`, off unless the user turned it on).
#[allow(clippy::must_use_candidate)]
pub fn tool_tuning() -> bool {
    tool_tuning_in(&settings_blocking())
}

/// [`tool_tuning`] read from the given settings.
#[must_use]
pub fn tool_tuning_in(settings: &Value) -> bool {
    settings
        .get("toolTuningEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Turns tool tuning on or off in the settings (`toolTuningEnabled`).
pub fn set_tool_tuning_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("toolTuningEnabled".to_owned(), Value::Bool(on));
    }
}

/// Whether threads untouched for three months shrink to a context file (`archiveOldThreads`, on unless turned off).
#[must_use]
pub fn archive_old_threads_in(settings: &Value) -> bool {
    settings
        .get("archiveOldThreads")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Turns archiving of old threads on or off in the settings.
pub fn set_archive_old_threads_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("archiveOldThreads".to_owned(), Value::Bool(on));
    }
}

/// Whether the computer and browser tools take notes on their runs and learn from them (`reflectOnUse`, on unless
/// turned off).
#[must_use]
pub fn reflect_on_use_in(settings: &Value) -> bool {
    settings
        .get("reflectOnUse")
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Turns that on or off in the settings.
pub fn set_reflect_on_use_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("reflectOnUse".to_owned(), Value::Bool(on));
    }
}

/// Whether idle sessions are turned into training records on this machine (`hivemindEnabled`, off until turned on).
#[must_use]
pub fn hivemind_in(settings: &Value) -> bool {
    settings
        .get("hivemindEnabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Turns hivemind on or off in the settings.
pub fn set_hivemind_in(settings: &mut Value, on: bool) {
    if let Some(object) = settings.as_object_mut() {
        object.insert("hivemindEnabled".to_owned(), Value::Bool(on));
    }
}

/// The model that reconstructs how the work went, chosen by the person (`hivemindModel`).
#[must_use]
pub fn hivemind_model_in(settings: &Value) -> Option<Selection> {
    pair(
        settings.pointer("/hivemindModel/provider"),
        settings.pointer("/hivemindModel/id"),
    )
}

/// Chooses the hivemind model in the settings, or clears the choice.
pub fn set_hivemind_model_in(settings: &mut Value, model: Option<&Selection>) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    match model {
        Some(m) => object.insert(
            "hivemindModel".to_owned(),
            serde_json::json!({ "provider": m.provider, "id": m.model }),
        ),
        None => object.remove("hivemindModel"),
    };
}

/// The model that writes tool patches while the app is idle (`toolTuningModel`). Chosen by the person, never guessed:
/// without one nothing runs.
#[must_use]
pub fn tool_tuning_model_in(settings: &Value) -> Option<Selection> {
    pair(
        settings.pointer("/toolTuningModel/provider"),
        settings.pointer("/toolTuningModel/id"),
    )
}

/// Chooses the tool tuning model in the settings, or clears the choice.
pub fn set_tool_tuning_model_in(settings: &mut Value, model: Option<&Selection>) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    match model {
        Some(m) => object.insert(
            "toolTuningModel".to_owned(),
            serde_json::json!({ "provider": m.provider, "id": m.model }),
        ),
        None => object.remove("toolTuningModel"),
    };
}

/// Writes the fallback chain into the settings: `fallbackModels` holds exactly `models`, and the old single
/// `fallbackModel` key is dropped, so a model that was removed does not come back.
pub fn set_fallbacks_in(settings: &mut Value, models: &[Selection]) {
    let Some(object) = settings.as_object_mut() else {
        return;
    };
    object.remove("fallbackModel");
    let list = models
        .iter()
        .map(|m| serde_json::json!({ "provider": m.provider, "id": m.model }))
        .collect();
    object.insert("fallbackModels".to_owned(), Value::Array(list));
}

/// The fallback chain as the settings hold it (no key check), in order, without repeats.
#[must_use]
pub fn fallbacks_from(settings: &Value) -> Vec<Selection> {
    let single = settings.get("fallbackModel").into_iter();
    let list = settings
        .get("fallbackModels")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let mut chain: Vec<Selection> = Vec::new();
    for entry in single.chain(list) {
        if let Some(found) = pair(entry.get("provider"), entry.get("id"))
            && !chain.contains(&found)
        {
            chain.push(found);
        }
    }
    chain
}

/// A Sarvam key comes from the person's phone through their account, so nobody may ever have picked a model here.
fn unpicked(wanted: Option<&str>, usable: impl Fn(&str) -> bool) -> Option<Selection> {
    let ours = wanted.is_none_or(|w| w == "sarvam") && usable("sarvam");
    ours.then(|| Selection {
        provider: "sarvam".to_owned(),
        model: "sarvam-105b".to_owned(),
    })
}

fn missing_provider() -> String {
    "set VIV_PROVIDER and a key (for example ANTHROPIC_API_KEY)".to_owned()
}

fn first_provider_with_key() -> Option<String> {
    DEFAULT_CHOICES
        .iter()
        .find(|id| key_for(id).is_some())
        .map(|id| (*id).to_owned())
}

/// The old app's last model, then its default model: the first whose provider is known and has a key.
fn from_settings(settings: &Value, only: Option<&str>) -> Option<Selection> {
    let last = pair(
        settings.pointer("/lastModel/provider"),
        settings.pointer("/lastModel/id"),
    );
    let default = pair(
        settings.get("defaultProvider"),
        settings.get("defaultModel"),
    );
    [last, default]
        .into_iter()
        .flatten()
        .filter(|s| only.is_none_or(|p| p == s.provider))
        .find(|s| is_usable(&s.provider))
}

fn pair(provider: Option<&Value>, model: Option<&Value>) -> Option<Selection> {
    let text = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    Some(Selection {
        provider: text(provider)?,
        model: text(model)?,
    })
}

/// Whether this provider is known and has a key.
#[must_use]
pub fn is_usable(provider: &str) -> bool {
    (provider == "vercel" || provider_spec(provider).is_some()) && key_for(provider).is_some()
}

/// The key for a provider: the one saved in Vivianne, else the usual variable. A remote client sends it to a server.
#[allow(clippy::must_use_candidate)]
pub fn key_for(provider: &str) -> Option<String> {
    stored_api_key(provider).or_else(|| match provider {
        "vercel" => std::env::var("AI_GATEWAY_API_KEY").ok(),
        other => get_env_api_key(other, None),
    })
}

/// The advisor the person picked (`advisorModel`), when its provider has a key. Any model may be picked.
#[must_use]
pub fn advisor() -> Option<Selection> {
    advisor_in(&settings_blocking()).filter(|s| is_usable(&s.provider))
}

/// [`advisor`] read from the given settings, without the key check.
#[must_use]
pub fn advisor_in(settings: &Value) -> Option<Selection> {
    let entry = settings.get("advisorModel")?;
    // Any model the person picked may advise: nothing judges a model's strength from its name.
    pair(entry.get("provider"), entry.get("id"))
}

/// The LLM council the person set up (`councilMembers`), a different setting from `advisorModel`: several models and
/// coding agents that each review the same finished work, not one bigger model a smaller one consults. `Ok(None)` is
/// no council (the setting was absent); `Err` says which rule failed, including an api member whose provider has no
/// key. A coding agent's own availability is only found out when it is actually run.
pub fn council() -> Result<Option<Vec<vivianne_core::council::Member>>, String> {
    council_in(&settings_blocking())
}

/// [`council`] read from the given settings.
pub fn council_in(settings: &Value) -> Result<Option<Vec<vivianne_core::council::Member>>, String> {
    use vivianne_core::council::Member;
    let Some(members) = vivianne_core::council::parse(settings)? else {
        return Ok(None);
    };
    for member in &members {
        if let Member::Api { provider, .. } = member
            && !is_usable(provider)
        {
            return Err(format!("{provider} has no key"));
        }
    }
    Ok(Some(members))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::council_in;

    #[test]
    fn no_setting_is_no_council_and_an_acp_member_needs_no_key() {
        assert_eq!(council_in(&json!({})), Ok(None));
        let s = json!({"councilMembers": [
            {"kind": "acp", "agent": "a"}, {"kind": "acp", "agent": "b"}, {"kind": "acp", "agent": "c"}]});
        assert_eq!(council_in(&s).unwrap().unwrap().len(), 3);
    }

    #[test]
    fn an_api_member_whose_provider_has_no_key_is_an_error() {
        // A provider nobody plausibly has a key for on a test machine must fail.
        let s = json!({"councilMembers": [
            {"kind": "api", "provider": "not-a-real-provider", "id": "x"},
            {"kind": "acp", "agent": "b"},
            {"kind": "acp", "agent": "c"}]});
        assert!(council_in(&s).unwrap_err().contains("no key"));
    }

    #[test]
    fn any_picked_model_is_an_advisor() {
        let on = json!({"advisorModel": {"provider": "anthropic", "id": "claude-opus-5-5"}});
        assert_eq!(
            advisor_in(&on).map(|s| s.model),
            Some("claude-opus-5-5".to_owned())
        );
        let any = json!({"advisorModel": {"provider": "groq", "id": "some-other-model"}});
        assert_eq!(
            advisor_in(&any).map(|s| s.model),
            Some("some-other-model".to_owned())
        );
        assert!(advisor_in(&json!({})).is_none());
    }

    use super::*;

    #[test]
    fn a_provider_nobody_knows_has_no_key() {
        assert_eq!(key_for("no-such-provider"), None);
        assert!(!is_usable("no-such-provider"));
    }

    #[test]
    fn settings_pairs_need_both_a_provider_and_a_model() {
        let s = json!({"lastModel": {"id": "gpt-5-nano", "provider": "openai"}, "defaultProvider": "nvidia"});
        assert_eq!(
            pair(s.pointer("/lastModel/provider"), s.pointer("/lastModel/id")),
            Some(Selection {
                provider: "openai".into(),
                model: "gpt-5-nano".into()
            })
        );
        assert_eq!(pair(s.get("defaultProvider"), s.get("defaultModel")), None);
        assert_eq!(pair(Some(&json!("")), Some(&json!("m"))), None);
    }

    #[test]
    fn the_fallback_chain_reads_the_single_entry_first_then_the_list_without_repeats() {
        let s = json!({
            "fallbackModel": {"provider": "openai", "id": "a"},
            "fallbackModels": [{"provider": "openai", "id": "a"}, {"provider": "google", "id": "b"}, {"id": "no-provider"}, null]
        });
        let got: Vec<_> = fallbacks_from(&s)
            .into_iter()
            .map(|f| (f.provider, f.model))
            .collect();
        assert_eq!(
            got,
            [
                ("openai".to_owned(), "a".to_owned()),
                ("google".to_owned(), "b".to_owned())
            ]
        );
        assert!(fallbacks_from(&json!({})).is_empty());
    }

    #[test]
    fn retrying_is_on_unless_the_settings_turn_it_off() {
        assert!(auto_retry_in(&json!({})));
        assert!(auto_retry_in(&json!({"autoRetryEnabled": true})));
        assert!(!auto_retry_in(&json!({"autoRetryEnabled": false})));
        let mut s = json!({"defaultModel": "m"});
        set_auto_retry_in(&mut s, false);
        assert_eq!(s, json!({"defaultModel": "m", "autoRetryEnabled": false}));
    }

    #[test]
    fn saving_the_fallbacks_writes_the_list_and_drops_the_single_entry() {
        let mut s =
            json!({"fallbackModel": {"provider": "openai", "id": "a"}, "defaultModel": "m"});
        set_fallbacks_in(
            &mut s,
            &[Selection {
                provider: "google".into(),
                model: "b/c".into(),
            }],
        );
        assert_eq!(
            s,
            json!({"defaultModel": "m", "fallbackModels": [{"provider": "google", "id": "b/c"}]})
        );
    }

    #[test]
    fn a_fallback_removed_from_the_list_stays_removed() {
        let mut s = json!({"fallbackModel": {"provider": "openai", "id": "a"}});
        set_fallbacks_in(&mut s, &[]);
        assert!(fallbacks_from(&s).is_empty());
    }

    #[test]
    fn settings_choose_nothing_when_no_provider_has_a_key() {
        let s = json!({"lastModel": {"id": "m", "provider": "no-such-provider"}});
        assert_eq!(from_settings(&s, None), None);
    }

    #[test]
    fn a_key_from_the_phone_is_enough_to_start() {
        let found = unpicked(None, |p| p == "sarvam").unwrap();
        assert_eq!(found.model, "sarvam-105b");
        assert!(unpicked(Some("openai"), |_| true).is_none());
        assert!(unpicked(None, |_| false).is_none());
    }
}
