//! The cloud search engine as the Memory page writes it to `settings.json` and reads it back. Nothing here touches the
//! real settings file: the JSON is built in the test.

use serde_json::json;

use super::load_engine;
use crate::values::Values;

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
