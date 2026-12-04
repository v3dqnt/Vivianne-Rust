//! The cloud search engine as the Memory page writes it to `settings.json` and reads it back. Nothing here touches the
//! real settings file: the JSON is built in the test.

use serde_json::json;

use super::{describe_test, embedder_value, load_engine, write_engine};
use crate::values::Values;

#[test]
fn a_supported_provider_and_model_are_saved_in_the_shape_the_engine_reads() {
    let value = embedder_value("cloud", "openai", "text-embedding-3-small").expect("accepted");
    assert_eq!(
        value,
        json!({"provider": "openai", "model": "text-embedding-3-small", "prefer": "cloud"})
    );
}

#[test]
fn only_the_four_cloud_providers_are_accepted() {
    for provider in ["openai", "nebius", "nvidia-nim", "nvidia"] {
        assert!(embedder_value("cloud", provider, "m").is_ok(), "{provider}");
    }
    let refused = embedder_value("cloud", "anthropic", "m").expect_err("not an embedder");
    assert!(refused.contains("openai"), "the error names what is accepted: {refused}");
}

#[test]
fn a_model_is_needed() {
    assert!(embedder_value("cloud", "openai", "  ").is_err());
}

#[test]
fn preferring_the_local_engine_keeps_the_engine_choice() {
    let value = embedder_value("local", "openai", "m").expect("accepted");
    assert_eq!(value["prefer"], "local");
}

#[test]
fn the_saved_engine_is_shown_when_the_dialog_opens() {
    let mut v = Values::default();
    let settings = json!({"memoryEmbedder": {"provider": "nebius", "model": "bge", "prefer": "cloud"}});
    load_engine(&settings, &mut v);
    assert_eq!(v.cloud_prefer, "cloud");
    assert_eq!(v.cloud_provider, "nebius");
    assert_eq!(v.cloud_model, "bge");
}

#[test]
fn with_no_saved_engine_the_page_says_local_and_leaves_the_cloud_fields_empty() {
    let mut v = Values::default();
    load_engine(&json!({}), &mut v);
    assert_eq!(v.cloud_prefer, "local");
    assert!(v.cloud_provider.is_empty() && v.cloud_model.is_empty());
}

#[test]
fn the_test_result_says_what_the_real_test_measured() {
    let report = json!({
        "model": "openai/text-embedding-3-small",
        "dimensions": 1536,
        "ms": 212,
        "similar": 0.81,
        "unrelated": 0.12,
        "ranksCorrectly": true
    });
    let text = describe_test(&report);
    assert!(text.contains("openai/text-embedding-3-small"), "{text}");
    assert!(text.contains("1536"), "{text}");
    assert!(text.contains("212 ms"), "{text}");
    assert!(text.contains("ranked correctly"), "{text}");
}

#[test]
fn saving_the_engine_keeps_every_other_setting() {
    let mut settings = json!({"autoRetry": false});
    write_engine(&mut settings, embedder_value("cloud", "nebius", "bge").expect("accepted"));
    assert_eq!(settings["autoRetry"], false);
    assert_eq!(settings["memoryEmbedder"]["model"], "bge");
}

#[test]
fn going_back_to_this_computer_with_nothing_filled_in_removes_the_saved_engine() {
    let mut settings = json!({"memoryEmbedder": {"provider": "openai", "model": "m", "prefer": "cloud"}});
    write_engine(&mut settings, embedder_value("local", "", " ").expect("accepted"));
    assert_eq!(settings, json!({}));
}
