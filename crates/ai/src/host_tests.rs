//! Tests for `host.rs`.

use super::*;
use crate::ai::auth::ApiKeyCredential;

fn api_key(key: Option<&str>) -> Credential {
    Credential::ApiKey(ApiKeyCredential {
        kind: "api_key".into(),
        key: key.map(str::to_owned),
        env: None,
    })
}

#[test]
fn a_blank_stored_key_is_no_key() {
    assert_eq!(key_in(api_key(Some("sk-1"))).as_deref(), Some("sk-1"));
    assert_eq!(key_in(api_key(Some("  "))), None);
    assert_eq!(key_in(api_key(None)), None);
}

#[test]
fn the_old_apps_auth_file_format_parses() {
    let file = r#"{"openai": {"type": "api_key", "key": "sk-1"}, "x": {"type": "o_auth", "accessToken": "t", "refreshToken": null, "expires": 1}}"#;
    let parsed: HashMap<String, Credential> = serde_json::from_str(file).unwrap();
    assert_eq!(
        parsed.get("openai").cloned().and_then(key_in).as_deref(),
        Some("sk-1")
    );
    assert_eq!(
        parsed.get("x").cloned().and_then(key_in).as_deref(),
        Some("t")
    );
}

#[test]
fn the_two_nvidia_ids_find_each_others_keys() {
    assert_eq!(provider_alias("nvidia"), Some("nvidia-nim"));
    assert_eq!(provider_alias("nvidia-nim"), Some("nvidia"));
    assert_eq!(provider_alias("openai"), None);
}

#[tokio::test]
async fn saved_credentials_cannot_be_written() {
    let store = SavedCredentials::default();
    assert!(store.delete("openai").await.is_err());
}

#[test]
fn background_work_keeps_the_given_model() {
    let model = ModelRef {
        id: "m".into(),
        provider: "p".into(),
        ..ModelRef::default()
    };
    assert_eq!(background_model(&model).id, "m");
}

fn scratch_file(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("viv-host-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[tokio::test]
async fn an_unreadable_settings_file_is_left_untouched() {
    let path = scratch_file("unreadable-settings.json");
    std::fs::write(&path, "{ \"sandbox\": ").unwrap();
    let result = update_settings_at(&path, |s| s["autoRetryEnabled"] = json!(false)).await;
    let kept = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(result.is_err());
    assert_eq!(kept, "{ \"sandbox\": ");
}

#[test]
fn remembering_a_model_never_wipes_an_unreadable_settings_file() {
    let path = scratch_file("last-model-unreadable.json");
    std::fs::write(&path, "{ \"councilMembers\": ").unwrap();
    let result = remember_last_model_at(&path, "google", "gemini");
    let kept = std::fs::read_to_string(&path).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(result.is_err());
    assert_eq!(kept, "{ \"councilMembers\": ");
}

#[test]
fn remembering_a_model_keeps_every_other_setting() {
    let path = scratch_file("last-model-kept.json");
    std::fs::write(&path, r#"{"advisorModel": "x"}"#).unwrap();
    remember_last_model_at(&path, "google", "gemini").unwrap();
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    assert_eq!(
        written,
        json!({"advisorModel": "x", "lastModel": {"id": "gemini", "provider": "google"}})
    );
}

#[tokio::test]
async fn a_missing_settings_file_is_created_with_the_change() {
    let path = scratch_file("missing-settings.json");
    let _ = std::fs::remove_file(&path);
    let result = update_settings_at(&path, |s| s["autoRetryEnabled"] = json!(false)).await;
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(result.is_ok());
    assert_eq!(written, json!({"autoRetryEnabled": false}));
}

#[tokio::test]
async fn other_keys_survive_an_update() {
    let path = scratch_file("kept-settings.json");
    std::fs::write(&path, r#"{"sandbox": "read-only"}"#).unwrap();
    let result = update_settings_at(&path, |s| s["shellTimeoutSecs"] = json!(30)).await;
    let written: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    assert!(result.is_ok());
    assert_eq!(
        written,
        json!({"sandbox": "read-only", "shellTimeoutSecs": 30})
    );
}
