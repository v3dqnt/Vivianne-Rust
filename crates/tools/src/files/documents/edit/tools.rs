//! Part of `edit.rs`.

use super::*;

// ─── tools ───────────────────────────────────────────────────────────────────

pub struct InspectDocumentTool {
    cwd: String,
}
impl InspectDocumentTool {
    pub fn new(cwd: String) -> Self {
        Self { cwd }
    }
}

#[async_trait]
impl Tool for InspectDocumentTool {
    fn name(&self) -> &str {
        "inspect_document"
    }
    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(rel) = args.get("path").and_then(|v| v.as_str()) else {
            return err("'path' is required");
        };
        let path = resolve_path(&self.cwd, rel);
        let display = path.display().to_string();
        let parts = match tokio::task::spawn_blocking(move || inspect(&path)).await {
            Ok(Ok(p)) => p,
            Ok(Err(e)) => return err(e),
            Err(e) => return err(format!("inspect task panicked: {e}")),
        };
        if parts.is_empty() {
            return ok(format!("{display} has no addressable text parts."), json!({ "kind": "documentParts", "path": display, "parts": [] }));
        }
        let listing = parts
            .iter()
            .map(|p| {
                let preview: String = p.text.chars().take(400).collect();
                format!("{}  [{}]  {preview}", p.id, if p.editable { "editable" } else { "read-only" })
            })
            .collect::<Vec<_>>()
            .join("\n");
        ok(
            format!("{} parts in {display}:\n{listing}\n\nEdit one with edit_document(path, part, text).", parts.len()),
            json!({ "kind": "documentParts", "path": display, "parts": parts }),
        )
    }
}

pub struct EditDocumentTool {
    cwd: String,
}
impl EditDocumentTool {
    pub fn new(cwd: String) -> Self {
        Self { cwd }
    }
}

#[async_trait]
impl Tool for EditDocumentTool {
    fn name(&self) -> &str {
        "edit_document"
    }
    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(rel) = args.get("path").and_then(|v| v.as_str()) else {
            return err("'path' is required");
        };
        let path = resolve_path(&self.cwd, rel);
        let display = path.display().to_string();
        if !path.exists() {
            return err(format!("{display} doesn't exist — create_document makes a new file; this edits an existing one"));
        }

        // Page deletion is a different shape of operation from a text edit, so
        // it takes its own argument rather than being encoded into `part`.
        if let Some(pages) = args.get("delete_pages").and_then(|v| v.as_array()) {
            let nums: Vec<u32> = pages.iter().filter_map(|v| v.as_u64()).map(|n| n as u32).collect();
            if nums.is_empty() {
                return err("'delete_pages' must be a non-empty array of page numbers");
            }
            let p = path.clone();
            let n = nums.clone();
            return match tokio::task::spawn_blocking(move || pdf_delete_pages(&p, &n)).await {
                Ok(Ok(())) => ok(
                    format!("Deleted page(s) {nums:?} from {display}."),
                    json!({ "kind": "document", "path": display, "format": "pdf" }),
                ),
                Ok(Err(e)) => err(e),
                Err(e) => err(format!("task panicked: {e}")),
            };
        }

        let (Some(part), Some(text)) = (
            args.get("part").and_then(|v| v.as_str()),
            args.get("text").and_then(|v| v.as_str()),
        ) else {
            return err("'part' and 'text' are both required — call inspect_document first to get part ids");
        };
        let (p, part_s, text_s) = (path.clone(), part.to_string(), text.to_string());
        match tokio::task::spawn_blocking(move || apply_edit(&p, &part_s, &text_s)).await {
            Ok(Ok(msg)) => ok(
                msg,
                json!({
                    "kind": "document",
                    "path": display,
                    "format": ext_of(&path),
                    "editedPart": part,
                }),
            ),
            Ok(Err(e)) => err(e),
            Err(e) => err(format!("task panicked: {e}")),
        }
    }
}
