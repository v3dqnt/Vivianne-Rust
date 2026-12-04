//! Automations: prompts that run on a schedule or when a file appears. The agent makes them; here they are listed,
//! switched on and off, and deleted.

use serde::Serialize;
use vivianne_runtime::automation::{self, Automation};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub id: String,
    pub name: String,
    pub prompt: String,
    pub enabled: bool,
    /// Fires on a new file here, not on a clock.
    pub folder: Option<String>,
    pub glob: Option<String>,
    pub cron: String,
    /// Milliseconds since 1970; none when it is off or fires on files.
    pub next_run: Option<u64>,
    pub last_run: Option<u64>,
}

#[must_use]
pub fn row(a: &Automation) -> Row {
    Row {
        id: a.id.clone(),
        name: a.name.clone(),
        prompt: a.prompt.clone(),
        enabled: a.enabled,
        folder: a.folder.clone(),
        glob: a.glob.clone(),
        cron: a.cron.clone(),
        next_run: a.next_run.filter(|_| a.enabled && a.folder.is_none()),
        last_run: a.last_run,
    }
}

#[must_use]
pub fn list() -> Vec<Row> {
    automation::list().iter().map(row).collect()
}

/// # Errors
/// No such automation, or a failed write.
pub fn set_enabled(id: &str, on: bool) -> Result<(), String> {
    automation::set_enabled(id, on).map(|_| ())
}

/// The interface asks first.
///
/// # Errors
/// No such automation, or a failed write.
pub fn delete(id: &str) -> Result<(), String> {
    automation::delete(id).map(|_| ())
}
