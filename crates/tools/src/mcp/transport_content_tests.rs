//! Tests for `transport.rs`.

use super::content_text;
use serde_json::json;

#[test]
fn non_text_content_is_named_instead_of_dropped() {
    let out = content_text(&[
        json!({ "type": "text", "text": "done" }),
        json!({ "type": "image", "mimeType": "image/png", "data": "AAAA" }),
        json!({ "type": "resource", "resource": { "uri": "file:///a.txt", "text": "hello" } }),
        json!({ "type": "resource", "resource": { "uri": "file:///b.bin", "blob": "AAAA" } }),
        json!({ "type": "resource_link", "uri": "https://x" }),
    ]);
    assert_eq!(
        out,
        "done\n[image (image/png, about 3 bytes) returned by the tool; not shown]\n[resource file:///a.txt]\nhello\n[resource file:///b.bin: binary, not shown]\n[resource link: https://x]"
    );
}
