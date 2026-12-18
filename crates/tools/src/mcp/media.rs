//! Pictures and sounds a tool returned, kept as files so the chat can show them.

use std::fmt::Write as _;

use serde_json::Value;

/// The most a returned picture or sound may weigh to be kept.
const MOST_MEDIA_BYTES: usize = 40 * 1024 * 1024;

/// Writes an image or sound a tool returned under `~/.viv/agent/media/tool/`, named by what it holds, so the chat can show it.
pub(super) fn keep(kind: &str, mime: &str, data: &str) -> Option<std::path::PathBuf> {
    use base64::Engine as _;
    use sha2::{Digest, Sha256};
    if data.is_empty() || data.len() > MOST_MEDIA_BYTES * 4 / 3 {
        return None;
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data)
        .ok()?;
    let ending = match mime.split(';').next().unwrap_or("").trim() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "audio/mpeg" | "audio/mp3" => "mp3",
        "audio/wav" | "audio/x-wav" | "audio/wave" => "wav",
        "audio/ogg" => "ogg",
        "audio/mp4" | "audio/aac" | "audio/m4a" => "m4a",
        _ if kind == "image" => "png",
        _ => "audio",
    };
    let name = Sha256::digest(&bytes)
        .iter()
        .take(8)
        .fold(String::new(), |mut name, b| {
            let _ = write!(name, "{b:02x}");
            name
        });
    let dir = crate::host::viv_home_path(&["agent", "media", "tool"]);
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{name}.{ending}"));
    if !path.exists() {
        std::fs::write(&path, bytes).ok()?;
    }
    Some(path)
}

/// A tool result's content as text. Text blocks are kept; anything else (an image, audio, an embedded resource) is named with its type
/// and size instead of disappearing, and an embedded resource's own text is included.
pub(crate) fn content_text(items: &[Value]) -> String {
    items
        .iter()
        .filter_map(|item| match item.get("type").and_then(|t| t.as_str()) {
            Some("text") => item.get("text").and_then(|t| t.as_str()).map(String::from),
            Some(kind @ ("image" | "audio")) => {
                let mime = item
                    .get("mimeType")
                    .and_then(|m| m.as_str())
                    .unwrap_or("unknown type");
                let data = item.get("data").and_then(|d| d.as_str()).unwrap_or("");
                // Kept as a file, named in the line the chat reads to show it (`Saved <kind> to <path>`).
                if let Some(path) = keep(kind, mime, data) {
                    return Some(format!("Saved {kind} to {}", path.display()));
                }
                Some(format!(
                    "[{kind} ({mime}, about {} bytes) returned by the tool; not shown]",
                    data.len() * 3 / 4
                ))
            }
            Some("resource") => {
                let r = item.get("resource");
                let uri = r
                    .and_then(|r| r.get("uri"))
                    .and_then(|u| u.as_str())
                    .unwrap_or("?");
                Some(
                    match r.and_then(|r| r.get("text")).and_then(|t| t.as_str()) {
                        Some(t) => format!("[resource {uri}]\n{t}"),
                        None => format!("[resource {uri}: binary, not shown]"),
                    },
                )
            }
            Some("resource_link") => item
                .get("uri")
                .and_then(|u| u.as_str())
                .map(|u| format!("[resource link: {u}]")),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod content_tests {
    use super::content_text;
    use serde_json::json;

    #[test]
    fn non_text_content_is_kept_and_named_so_the_chat_shows_it() {
        let out = content_text(&[
            json!({ "type": "text", "text": "done" }),
            json!({ "type": "image", "mimeType": "image/png", "data": "AAAA" }),
            json!({ "type": "image", "mimeType": "image/png", "data": "***not base64***" }),
            json!({ "type": "resource", "resource": { "uri": "file:///a.txt", "text": "hello" } }),
            json!({ "type": "resource_link", "uri": "https://x" }),
        ]);
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines[0], "done");
        let kept = lines[1]
            .strip_prefix("Saved image to ")
            .expect("a kept picture is named by its path");
        assert!(std::path::Path::new(kept).exists());
        assert_eq!(
            lines[2..].join("\n"),
            "[image (image/png, about 12 bytes) returned by the tool; not shown]\n[resource file:///a.txt]\nhello\n[resource link: https://x]"
        );
    }
}
