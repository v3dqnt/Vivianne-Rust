//! The audit log: `<home>/apps/audit.jsonl`, one line per call and per tool a micro-app session ran. Append only.
//!
//! A line holds the app, what happened and how it ended. Never a token, a prompt or a model's text (R4.8).

use std::io::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Line<'a> {
    /// Seconds since the Unix epoch.
    pub at: u64,
    pub app: &'a str,
    /// A method name (`session.start`) or `tool:<name>`.
    pub what: &'a str,
    /// `ok`, an error code's name, or a tool's `ok` / `error` / `refused`.
    pub outcome: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session: Option<&'a str>,
}

#[derive(Debug, Clone)]
pub struct Audit {
    path: PathBuf,
}

impl Audit {
    #[must_use]
    pub fn new(home: &Path) -> Self {
        Self {
            path: home.join("apps").join("audit.jsonl"),
        }
    }

    /// Writes one line. A failure is returned so the caller can refuse the call instead of acting unlogged.
    pub fn write(&self, line: &Line<'_>) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let mut text = serde_json::to_string(line).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .map_err(|e| format!("apps/audit.jsonl: {e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_append() {
        let home = std::env::temp_dir().join(format!("viv-app-audit-{}", std::process::id()));
        let audit = Audit::new(&home);
        for what in ["hello", "session.start"] {
            audit
                .write(&Line {
                    at: 1,
                    app: "notes",
                    what,
                    outcome: "ok",
                    session: None,
                })
                .unwrap();
        }
        let text = std::fs::read_to_string(home.join("apps/audit.jsonl")).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.contains(r#""what":"session.start""#));
        let _ = std::fs::remove_dir_all(&home);
    }
}
