//! Part of `manager.rs`.

use super::*;

/// Rename the symbol at a 1-based position everywhere the server finds it, applying the edit inside the workspace. Returns one line per change.
pub async fn rename(path: &str, root_dir: &str, line: u32, col: u32, new_name: &str, apply: bool) -> Result<Vec<String>, String> {
    if new_name.trim().is_empty() {
        return Err("the new name is empty".into());
    }
    let c = client(path, root_dir).await?;
    if !c.has("renameProvider").await {
        return Err("this language server does not rename".into());
    }
    let mut params = c.position_params(path, line, col).await?;
    params["newName"] = json!(new_name);
    let edit = c.call("textDocument/rename", params).await?;
    if edit.is_null() {
        return Err("the server found nothing to rename at that position".into());
    }
    if !apply {
        return crate::lsp::edits::describe(root_dir, &edit).map(|mut lines| {
            lines.insert(0, "Preview (nothing was changed):".into());
            lines
        });
    }
    apply_and_refresh(&c, root_dir, &edit).await
}

pub(super) async fn apply_and_refresh(c: &LspClient, root_dir: &str, edit: &Value) -> Result<Vec<String>, String> {
    let done = crate::lsp::edits::apply_workspace_edit(root_dir, edit).await?;
    for p in crate::lsp::edits::touched(edit) {
        c.refresh(&p).await;
    }
    // Files the server did not write itself: it is told, as an editor's file watcher would.
    c.notify_watched(&crate::lsp::edits::watched_changes(edit)).await;
    Ok(done)
}

/// What a code-action request lists: the title, the kind, and whether it changes files itself.
pub async fn code_actions(path: &str, root_dir: &str, line: u32, col: u32, end_line: Option<u32>, end_col: Option<u32>) -> Result<Vec<Value>, String> {
    let c = client(path, root_dir).await?;
    if !c.has("codeActionProvider").await {
        return Err("this language server offers no code actions".into());
    }
    let start = c.position_params(path, line, col).await?;
    let pos = start["position"].clone();
    let end = match (end_line, end_col) {
        (Some(l), Some(ec)) => c.position_params(path, l, ec).await?["position"].clone(),
        _ => pos.clone(),
    };
    let diagnostics: Vec<Value> = c.diagnostics.lock().await.get(&path_key(path)).map(|p| p.items.iter().filter(|d| d.range.start.line == pos["line"].as_u64().unwrap_or(0) as u32).filter_map(|d| serde_json::to_value(d).ok()).collect()).unwrap_or_default();
    let ask = |only: Option<Value>| {
        let mut context = json!({ "diagnostics": diagnostics, "triggerKind": 1 });
        if let Some(o) = only {
            context["only"] = o;
        }
        c.call("textDocument/codeAction", json!({ "textDocument": { "uri": path_to_uri(path) }, "range": { "start": pos, "end": end }, "context": context }))
    };
    // Some servers (typescript-language-server) return source actions only when asked for them by kind: ask both ways and merge.
    let plain = ask(None).await?;
    let source = ask(Some(json!(["source"]))).await.unwrap_or(Value::Null);
    Ok(merge_actions(plain.as_array().cloned().unwrap_or_default(), source.as_array().cloned().unwrap_or_default()))
}

/// Two lists of code actions as one, without the same title and kind twice.
pub(crate) fn merge_actions(mut first: Vec<Value>, second: Vec<Value>) -> Vec<Value> {
    let id = |a: &Value| format!("{}|{}", a.get("kind").and_then(|k| k.as_str()).unwrap_or(""), a.get("title").and_then(|t| t.as_str()).unwrap_or(""));
    let seen: std::collections::HashSet<String> = first.iter().map(&id).collect();
    first.extend(second.into_iter().filter(|a| !seen.contains(&id(a))));
    first
}

/// Run the `index`th action `code_actions` listed for the same position: its edit is applied inside the workspace, and a command is sent to the
/// server (which asks us to apply what it changes).
pub async fn apply_code_action(path: &str, root_dir: &str, line: u32, col: u32, end_line: Option<u32>, end_col: Option<u32>, index: usize) -> Result<Vec<String>, String> {
    let actions = code_actions(path, root_dir, line, col, end_line, end_col).await?;
    let mut action = actions.get(index).cloned().ok_or_else(|| format!("there is no action {index} (the server listed {})", actions.len()))?;
    let c = client(path, root_dir).await?;
    if action.get("edit").is_none() && action.get("command").is_none() && c.has("codeActionProvider").await {
        // Lazily filled: ask the server to finish it.
        if let Ok(full) = c.call("codeAction/resolve", action.clone()).await {
            if !full.is_null() {
                action = full;
            }
        }
    }
    let mut done = Vec::new();
    if let Some(edit) = action.get("edit").filter(|e| !e.is_null()) {
        done.extend(apply_and_refresh(&c, root_dir, edit).await?);
    }
    if let Some(cmd) = action.get("command").filter(|c| c.is_object()) {
        // A bare `Command` has the name in "command"; a `CodeAction` holds one as an object.
        c.call("workspace/executeCommand", json!({ "command": cmd["command"], "arguments": cmd.get("arguments").cloned().unwrap_or(json!([])) })).await?;
        done.push(format!("ran the server's command {}", cmd["command"].as_str().unwrap_or("")));
    } else if let Some(name) = action.get("command").and_then(|c| c.as_str()) {
        c.call("workspace/executeCommand", json!({ "command": name, "arguments": action.get("arguments").cloned().unwrap_or(json!([])) })).await?;
        done.push(format!("ran the server's command {name}"));
    }
    if done.is_empty() {
        return Err("that action changes nothing".into());
    }
    Ok(done)
}

/// Move a file, letting the server fix what refers to it first when it can (`workspace/willRenameFiles`).
pub async fn rename_file(from: &str, to: &str, root_dir: &str) -> Result<Vec<String>, String> {
    for p in [from, to] {
        if !crate::lsp::edits::inside_root(Path::new(p), root_dir) {
            return Err(format!("{p} is outside the workspace"));
        }
    }
    if !Path::new(from).exists() {
        return Err(format!("{from} does not exist"));
    }
    if Path::new(to).exists() {
        return Err(format!("{to} already exists"));
    }
    let mut done = Vec::new();
    let c = client_for(from, root_dir).await.ok().flatten();
    let pairs = file_pairs(from, to)?;
    let files = json!({ "files": pairs.iter().map(|(o, n)| json!({ "oldUri": path_to_uri(o), "newUri": path_to_uri(n) })).collect::<Vec<_>>() });
    // If the server can say what the move breaks and fails to, nothing is moved: a half-done move leaves imports pointing nowhere.
    let edit = match &c {
        Some(c) if c.capabilities().await.pointer("/workspace/fileOperations/willRename").is_some() => match c.call("workspace/willRenameFiles", files.clone()).await {
            Ok(v) if !v.is_null() => Some(v),
            Ok(_) => None,
            Err(e) => return Err(format!("the language server could not work out what the move changes ({e}); nothing was moved")),
        },
        _ => None,
    };
    // What the edit will overwrite, kept so a failed move puts it back.
    let mut snapshots: Vec<(std::path::PathBuf, String)> = Vec::new();
    if let Some(edit) = &edit {
        for p in crate::lsp::edits::touched(edit) {
            if let Ok(text) = std::fs::read_to_string(&p) {
                snapshots.push((std::path::PathBuf::from(p), text));
            }
        }
    }
    if let (Some(c), Some(edit)) = (&c, &edit) {
        done.extend(apply_and_refresh(c, root_dir, edit).await?);
    }
    let moved = async {
        if let Some(dir) = Path::new(to).parent() {
            tokio::fs::create_dir_all(dir).await.map_err(|e| e.to_string())?;
        }
        tokio::fs::rename(from, to).await.map_err(|e| format!("can't move {from}: {e}"))
    }
    .await;
    if let Err(e) = moved {
        for (p, text) in &snapshots {
            let _ = crate::files::guard::write_atomic(p, text.as_bytes()).await;
        }
        return Err(format!("{e}; the reference edits were undone"));
    }
    done.push(format!("moved {from} to {to}"));
    if let Some(c) = &c {
        let _ = c.call("workspace/didRenameFiles", files).await;
    }
    if edit.is_none() {
        done.push("the server did not update references to the file; check the imports".into());
    }
    Ok(done)
}

/// The `(old, new)` path of every file a move touches: the file itself, or every file under a directory (at most `MAX_RENAME_PAIRS`).
pub(crate) fn file_pairs(from: &str, to: &str) -> Result<Vec<(String, String)>, String> {
    let src = Path::new(from);
    if !src.is_dir() {
        return Ok(vec![(from.to_string(), to.to_string())]);
    }
    let mut out = Vec::new();
    let mut stack = vec![src.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).map_err(|e| format!("can't read {}: {e}", dir.display()))?.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if p.is_dir() {
                if !crate::builtin::ALWAYS_SKIP_DIRS.contains(&name.as_str()) {
                    stack.push(p);
                }
            } else if let Ok(rel) = p.strip_prefix(src) {
                out.push((p.to_string_lossy().into_owned(), Path::new(to).join(rel).to_string_lossy().into_owned()));
                if out.len() > MAX_RENAME_PAIRS {
                    return Err(format!("that folder holds more than {MAX_RENAME_PAIRS} files; move it with a shell command instead"));
                }
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Format a file with its server, using the file's `.editorconfig` or its own indentation. `Ok(false)`: it was already formatted.
pub async fn format_file(path: &str, root_dir: &str) -> Result<bool, String> {
    let c = client(path, root_dir).await?;
    if !c.has("documentFormattingProvider").await {
        return Err("this language server does not format".into());
    }
    let text = tokio::fs::read_to_string(path).await.map_err(|e| format!("can't read {path}: {e}"))?;
    c.touch_file(path).await?;
    let options = crate::lsp::edits::formatting_options(Path::new(path), &text, root_dir);
    let result = c.call("textDocument/formatting", json!({ "textDocument": { "uri": path_to_uri(path) }, "options": options })).await?;
    let edits = result.as_array().cloned().unwrap_or_default();
    if edits.is_empty() {
        return Ok(false);
    }
    let formatted = crate::lsp::edits::apply_text_edits(&text, &edits)?;
    if formatted == text {
        return Ok(false);
    }
    crate::files::guard::write_atomic(Path::new(path), formatted.as_bytes()).await.map_err(|e| e.to_string())?;
    // Our own write: the agent's next edit of this file must not be refused as "changed on disk since you read it".
    crate::files::guard::observe(Path::new(path));
    c.refresh(path).await;
    Ok(true)
}

/// A request the tools do not wrap, sent as given.
pub async fn raw_request(path: &str, root_dir: &str, method: &str, params: Value) -> Result<Value, String> {
    client(path, root_dir).await?.call(method, params).await
}
