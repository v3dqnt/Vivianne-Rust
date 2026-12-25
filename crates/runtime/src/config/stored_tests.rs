//! The saved shell timeout and subagent limit, read from settings JSON passed in (no disk).

use serde_json::json;

use super::{max_active_in, shell_timeout_in};

#[test]
fn the_shell_timeout_is_the_saved_one_kept_within_its_range() {
    assert_eq!(shell_timeout_in(&json!({})), 120);
    assert_eq!(shell_timeout_in(&json!({"shellTimeoutSecs": 30})), 30);
    assert_eq!(shell_timeout_in(&json!({"shellTimeoutSecs": 1})), 5);
    assert_eq!(shell_timeout_in(&json!({"shellTimeoutSecs": 9999})), 600);
    assert_eq!(shell_timeout_in(&json!({"shellTimeoutSecs": "soon"})), 120);
    assert_eq!(shell_timeout_in(&json!({"shellTimeoutSecs": -4})), 120);
}

#[test]
fn the_subagent_limit_is_the_saved_one_kept_within_its_range() {
    assert_eq!(max_active_in(&json!({})), 6);
    assert_eq!(max_active_in(&json!({"maxActiveSubagents": 3})), 3);
    assert_eq!(max_active_in(&json!({"maxActiveSubagents": 0})), 1);
    assert_eq!(max_active_in(&json!({"maxActiveSubagents": 99})), 16);
}

#[test]
fn a_repository_file_cannot_set_the_shell_timeout_or_the_subagent_limit() {
    let project =
        crate::config::parse_project(r#"{"shellTimeoutSecs": 600, "maxActiveSubagents": 16}"#);
    assert_eq!(project.warnings.len(), 2);
}

#[test]
fn the_resolved_settings_carry_the_shell_timeout_and_the_subagent_limit() {
    let got = crate::config::resolve_with(
        std::path::Path::new("C:/work/app"),
        None,
        &|_| None,
        &json!({"shellTimeoutSecs": 30, "maxActiveSubagents": 3}),
        &crate::config::ProjectConfig::default(),
    );
    assert_eq!(got.shell_timeout_secs.value, 30);
    assert_eq!(got.max_active_subagents.value, 3);
}

#[test]
fn the_economy_experiment_is_off_unless_turned_on_and_a_repository_cannot_turn_it_on() {
    let ws = std::path::Path::new("C:/work/app");
    let project = crate::config::ProjectConfig::default();
    let off = crate::config::resolve_with(ws, None, &|_| None, &json!({}), &project);
    assert!(!off.economy_tools.value);
    let saved = crate::config::resolve_with(
        ws,
        None,
        &|_| None,
        &json!({"economyTools": true}),
        &project,
    );
    assert!(saved.economy_tools.value);
    let env_off = crate::config::resolve_with(
        ws,
        None,
        &|k| (k == "VIV_ECONOMY_TOOLS").then(|| "0".to_owned()),
        &json!({"economyTools": true}),
        &project,
    );
    assert!(
        !env_off.economy_tools.value,
        "the environment wins over settings.json"
    );
    let repo = crate::config::parse_project(r#"{"economyTools": true}"#);
    assert_eq!(repo.warnings.len(), 1, "a repository's file may not set it");
    let listed = crate::config::list(&saved);
    assert!(
        listed
            .iter()
            .any(|(k, v, _)| *k == "economy_tools" && v == "true")
    );
}
