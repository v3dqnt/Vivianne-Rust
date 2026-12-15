//! Tests for `routing.rs`.

use super::*;

fn model(id: &str, provider: &str) -> ModelRef {
    ModelRef {
        id: id.into(),
        name: id.into(),
        api: "openai-chat".into(),
        provider: provider.into(),
        ..ModelRef::default()
    }
}
fn cfg(enabled: bool, quick: Option<ModelRef>) -> Config {
    Config {
        enabled,
        quick,
        auto: false,
        tiers: [None, None, None],
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
    }
}

#[test]
fn the_router_is_recognised_by_provider_and_id() {
    let r = ModelRef {
        id: ROUTER_ID.into(),
        provider: ROUTER_PROVIDER.into(),
        ..ModelRef::default()
    };
    assert!(is_router(&r));
    assert!(
        !is_router(&model("viv-auto", "nebius")),
        "a real provider's model with that id is not the router"
    );
}

#[test]
fn tiers_match_the_model_to_the_difficulty() {
    let default = model("ultra", "nebius");
    let c = Config {
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
        enabled: true,
        quick: Some(model("nano-quick", "nebius")),
        auto: true,
        tiers: [
            Some(model("nano", "nebius")),
            Some(model("super", "nebius")),
            Some(model("ultra-tier", "nebius")),
        ],
    };
    let all = |_: &ModelRef| true;
    assert_eq!(choose_tier(&c, Difficulty::Easy, &default, all).id, "nano");
    assert_eq!(
        choose_tier(&c, Difficulty::Medium, &default, all).id,
        "super"
    );
    assert_eq!(
        choose_tier(&c, Difficulty::Hard, &default, all).id,
        "ultra-tier"
    );
}

#[test]
fn a_missing_tier_never_drops_to_a_smaller_model() {
    let default = model("ultra", "nebius");
    // No medium tier: a medium task takes the hard one, not the easy one.
    let c = Config {
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
        enabled: true,
        quick: None,
        auto: true,
        tiers: [
            Some(model("nano", "nebius")),
            None,
            Some(model("big", "nebius")),
        ],
    };
    assert_eq!(
        choose_tier(&c, Difficulty::Medium, &default, |_| true).id,
        "big"
    );
    // Nothing for hard at all: the caller's model.
    let c = Config {
        enabled: true,
        quick: None,
        auto: true,
        tiers: [Some(model("nano", "nebius")), None, None],
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
    };
    assert_eq!(
        choose_tier(&c, Difficulty::Hard, &default, |_| true).id,
        "ultra"
    );
    // Easy work with no easy tier uses the quick model.
    let c = Config {
        enabled: true,
        quick: Some(model("q", "nebius")),
        auto: true,
        tiers: [None, None, None],
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
    };
    assert_eq!(
        choose_tier(&c, Difficulty::Easy, &default, |_| true).id,
        "q"
    );
}

#[test]
fn tiers_do_nothing_when_off_or_without_a_key() {
    let default = model("ultra", "nebius");
    let mut c = Config {
        enabled: true,
        quick: None,
        auto: false,
        tiers: [Some(model("nano", "nebius")), None, None],
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
    };
    assert_eq!(
        choose_tier(&c, Difficulty::Easy, &default, |_| true).id,
        "ultra"
    );
    c.auto = true;
    assert_eq!(
        choose_tier(&c, Difficulty::Easy, &default, |_| false).id,
        "ultra",
        "no key for the tier's provider"
    );
}

#[test]
fn routing_only_applies_when_on_set_and_keyed() {
    let smart = model("ultra", "nebius");
    let quick = model("nano", "nebius");
    assert_eq!(
        choose(&cfg(true, Some(quick.clone())), &smart, true).id,
        "nano"
    );
    assert_eq!(
        choose(&cfg(false, Some(quick.clone())), &smart, true).id,
        "ultra",
        "off means the caller's model"
    );
    assert_eq!(
        choose(&cfg(true, None), &smart, true).id,
        "ultra",
        "no quick model chosen"
    );
    assert_eq!(
        choose(&cfg(true, Some(quick)), &smart, false).id,
        "ultra",
        "no key for the quick model's provider"
    );
}

#[test]
fn the_setting_is_parsed_and_malformed_means_off() {
    let v = serde_json::json!({
        "enabled": true,
        "quick": { "id": "nvidia/nemotron-3-nano", "name": "Nemotron 3 Nano", "api": "openai-chat", "provider": "nebius", "baseUrl": null, "maxTokens": 4096, "contextWindow": 131072 }
    });
    let c = parse_config(Some(&v));
    assert!(c.enabled);
    let q = c.quick.unwrap();
    assert_eq!(
        (
            q.id.as_str(),
            q.provider.as_str(),
            q.max_tokens,
            q.context_window
        ),
        ("nvidia/nemotron-3-nano", "nebius", 4096, 131072)
    );
    assert!(!parse_config(None).enabled);
    assert!(parse_config(Some(
        &serde_json::json!({ "enabled": true, "quick": { "id": "x" } })
    ))
    .quick
    .is_none());
}

#[test]
fn a_saved_routing_setting_reads_back_the_same() {
    let cfg = Config {
        sorter: Sorter::Rules,
        custom: Vec::new(),
        auto_thinking: false,
        enabled: true,
        auto: true,
        quick: Some(model("q", "nebius")),
        tiers: [
            Some(model("e", "openai")),
            None,
            Some(model("h", "anthropic")),
        ],
    };
    let value = serde_json::json!({
        "enabled": cfg.enabled, "auto": cfg.auto, "quick": cfg.quick.as_ref().map(model_to_value),
        "tiers": {"easy": cfg.tiers[0].as_ref().map(model_to_value), "medium": null, "hard": cfg.tiers[2].as_ref().map(model_to_value)},
    });
    let back = parse_config(Some(&value));
    assert!(back.enabled && back.auto);
    assert_eq!(back.quick.map(|m| m.id), Some("q".to_owned()));
    assert_eq!(
        back.tiers
            .each_ref()
            .map(|t| t.as_ref().map(|m| m.id.clone())),
        [Some("e".to_owned()), None, Some("h".to_owned())]
    );
}

#[test]
fn only_read_only_tool_lists_count_as_exploring() {
    let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let looks = |t: &str| ["read", "grep", "glob", "web_search"].contains(&t);
    assert!(is_read_only(
        Some(&l(&["read", "grep", "glob", "web_search"])),
        looks
    ));
    assert!(!is_read_only(Some(&l(&["read", "edit"])), looks));
    assert!(!is_read_only(Some(&l(&["read", "bash"])), looks));
    assert!(!is_read_only(None, looks), "full access is not read-only");
    assert!(!is_read_only(Some(&[]), looks));
}

#[test]
fn savings_price_the_same_tokens_at_the_chat_models_rate() {
    let used = DayUsage {
        input: 1_000_000,
        output: 200_000,
        cache_read: 0,
        cache_write: 0,
        cost: 0.30,
        saved: 0.0,
        requests: 40,
        has_unknown_cost: false,
    };
    let s = savings(&used, Some(2.50));
    assert_eq!(s.actual_usd, Some(0.30));
    assert!((s.saved_usd.unwrap() - 2.20).abs() < 1e-9);
    assert_eq!(s.requests, 40);
}

#[test]
fn an_unpriced_model_makes_no_dollar_claim() {
    let unpriced = DayUsage {
        input: 500,
        output: 50,
        cost: 0.0,
        requests: 3,
        has_unknown_cost: true,
        ..DayUsage::default()
    };
    let s = savings(&unpriced, Some(1.0));
    assert_eq!(s.saved_usd, None);
    assert_eq!(s.actual_usd, None);
    let priced = DayUsage {
        cost: 0.1,
        requests: 1,
        has_unknown_cost: false,
        ..DayUsage::default()
    };
    assert_eq!(
        savings(&priced, None).saved_usd,
        None,
        "the chat model has no price"
    );
}
