//! The saved settings read into `Values` (no disk: the settings JSON is passed in).

use serde_json::json;

use vivianne_runtime::config::stored::DEFAULT_MAX_ACTIVE_SUBAGENTS;

use super::{apply, parse_fallback, record_result, write_limit};
use crate::values::{Limit, Values};

#[test]
fn a_saved_retry_setting_is_shown_when_the_dialog_opens() {
    let mut v = Values::default();
    v.retry_transient = true;
    apply(&mut v, &json!({"autoRetryEnabled": false}));
    assert!(!v.retry_transient);
}

#[test]
fn retrying_is_shown_on_when_nothing_is_saved() {
    let mut v = Values::default();
    v.retry_transient = false;
    apply(&mut v, &json!({}));
    assert!(v.retry_transient);
}

#[test]
fn the_saved_fallbacks_are_listed_in_order_with_the_old_single_entry_first() {
    let mut v = Values::default();
    apply(
        &mut v,
        &json!({
            "fallbackModel": {"provider": "openai", "id": "a"},
            "fallbackModels": [{"provider": "google", "id": "b/c"}]
        }),
    );
    let shown: Vec<String> = v.fallbacks.iter().map(|f| f.label()).collect();
    assert_eq!(shown, ["openai/a", "google/b/c"]);
}

#[test]
fn a_fallback_is_typed_as_provider_slash_model_split_at_the_first_slash() {
    let parsed = parse_fallback("openrouter/meta/llama-3").unwrap();
    assert_eq!((parsed.provider.as_str(), parsed.id.as_str()), ("openrouter", "meta/llama-3"));
}

#[test]
fn a_fallback_without_both_a_provider_and_a_model_is_refused() {
    for text in ["gpt-5-nano", "/gpt-5-nano", "openai/", "  ", "openai/ "] {
        assert!(parse_fallback(text).is_err(), "{text:?} should be refused");
    }
}

fn limit(id: &str, default: f64) -> Limit {
    Limit {
        id: id.to_owned(),
        label: String::new(),
        unit: String::new(),
        min: 1.0,
        max: 600.0,
        default,
        value: default,
        hint: String::new(),
    }
}

#[test]
fn the_saved_shell_timeout_and_subagent_limit_are_shown_when_the_dialog_opens() {
    let mut v = Values::default();
    v.limits = vec![limit("shellTimeoutSecs", 120.0), limit("maxActiveSubagents", 6.0)];
    apply(&mut v, &json!({"shellTimeoutSecs": 30, "maxActiveSubagents": 3}));
    assert_eq!((v.limits[0].value, v.limits[1].value), (30.0, 3.0));
}

#[test]
fn with_nothing_saved_the_subagent_default_is_the_runtimes_real_default() {
    let mut v = Values::default();
    crate::defaults::fill(&mut v);
    let subagents = v.limits.iter().find(|l| l.id == "maxActiveSubagents").expect("limit");
    assert_eq!(subagents.default, DEFAULT_MAX_ACTIVE_SUBAGENTS as f64);
    assert_eq!(subagents.value, DEFAULT_MAX_ACTIVE_SUBAGENTS as f64);
}

#[test]
fn a_limit_is_saved_as_a_whole_number_under_its_key() {
    let mut s = json!({"defaultModel": "m"});
    write_limit(&mut s, "shellTimeoutSecs", 30.4);
    assert_eq!(s, json!({"defaultModel": "m", "shellTimeoutSecs": 30}));
}

#[test]
fn a_failed_save_is_kept_for_the_page_to_show_and_a_good_one_clears_it() {
    let values: crate::values::Shared = std::rc::Rc::new(std::cell::RefCell::new(Values::default()));
    record_result(&values, Err("disk full".to_owned()));
    assert!(values.borrow().save_error.as_deref().unwrap_or("").contains("disk full"));
    record_result(&values, Ok(()));
    assert!(values.borrow().save_error.is_none());
}
