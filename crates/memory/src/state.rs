//! Whether a project remembers, and where its memory is kept.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use vivianne_ai::host::ModelRef;

/// Stands for the person's own memory, which goes with them into every project.
pub const USER_ROOT: &str = "<user>";

/// Stands for the memory of all projects together, for coding agents.
pub(crate) const CODE_ROOT: &str = "<code>";

/// A project's switches (`state.json` beside its memory). Off until the person turns memory on.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryState {
    #[serde(default)]
    pub enabled: bool,
    /// Whether a model draws lasting facts from the notes, which costs a small call now and then.
    #[serde(default)]
    pub extraction_enabled: bool,
    /// The model that last worked here, for work outside a turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_model: Option<ModelRef>,
    /// What an older build kept here. It is written back as it was.
    #[serde(flatten)]
    rest: serde_json::Map<String, serde_json::Value>,
}

/// The folder a memory lives in.
pub(crate) fn dir(root: &str) -> PathBuf {
    // Tests never touch the person's own memory.
    #[cfg(test)]
    {
        static HOME: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| {
            let home =
                std::env::temp_dir().join(format!("viv-memory-tests-{}", std::process::id()));
            // A process before this one may have had its number.
            let _ = std::fs::remove_dir_all(&home);
            home
        });
        let home = &*HOME;
        if root == USER_ROOT {
            return home.join("user-memory");
        }
        if root == CODE_ROOT {
            return home.join("code-memory");
        }
        crate::paths::project_memory_dir_in(&home.join("projects"), Path::new(root), &|_| false)
    }
    #[cfg(not(test))]
    {
        use std::collections::HashMap;
        use std::sync::{LazyLock, Mutex, PoisonError};
        // Worked out once for each folder: it is resolved and hashed.
        static PLACES: LazyLock<Mutex<HashMap<String, PathBuf>>> = LazyLock::new(Default::default);
        if root == USER_ROOT {
            return vivianne_ai::paths::viv_home_path(&["user-memory"]);
        }
        if root == CODE_ROOT {
            return vivianne_ai::paths::viv_home_path(&["code-memory"]);
        }
        PLACES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(root.to_owned())
            .or_insert_with(|| crate::paths::project_memory_dir(Path::new(root)))
            .clone()
    }
}

/// The switches as they are now.
pub async fn state_snapshot(root: &str) -> MemoryState {
    let Ok(text) = tokio::fs::read_to_string(dir(root).join("state.json")).await else {
        return MemoryState::default();
    };
    let mut state: MemoryState = serde_json::from_str(&text).unwrap_or_default();
    // An address in a file would have background work send the person's key there. The provider's own is used.
    if let Some(model) = state.last_model.as_mut() {
        model.base_url = None;
    }
    state
}

async fn change(root: &str, change: impl FnOnce(&mut MemoryState)) -> Result<(), String> {
    static WRITING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _held = WRITING.lock().await;
    let mut state = state_snapshot(root).await;
    change(&mut state);
    let value = serde_json::to_value(&state).map_err(|e| e.to_string())?;
    let dir = dir(root);
    std::fs::create_dir_all(&dir).map_err(|e| format!("memory could not be written: {e}"))?;
    vivianne_ai::paths::write_json_atomic(&dir.join("state.json"), &value)
        .map_err(|e| format!("memory could not be written: {e}"))
}

/// Turns memory on for a project.
///
/// # Errors
/// The switch could not be written.
pub async fn enable(root: &str) -> Result<(), String> {
    change(root, |s| s.enabled = true).await
}

/// Turns memory off for a project. What it holds stays.
///
/// # Errors
/// The switch could not be written.
pub async fn disable(root: &str) -> Result<(), String> {
    change(root, |s| s.enabled = false).await
}

/// Whether a model draws facts from the notes.
///
/// # Errors
/// The switch could not be written.
pub async fn configure_extraction(root: &str, on: bool) -> Result<(), String> {
    change(root, |s| s.extraction_enabled = on).await
}

/// Notes which model worked here last.
pub(crate) async fn note_model(root: &str, model: &ModelRef) {
    if model.id.is_empty() {
        return;
    }
    let state = state_snapshot(root).await;
    let same = state
        .last_model
        .is_some_and(|m| m.id == model.id && m.provider == model.provider);
    if state.enabled && !same {
        let model = ModelRef {
            base_url: None,
            ..model.clone()
        };
        let _ = change(root, |s| s.last_model = Some(model)).await;
    }
}
