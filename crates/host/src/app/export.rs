//! Writing a thread to a file, with secrets taken out.

use std::path::{Path, PathBuf};

use serde::Serialize;
use vivianne_runtime::export::Options;
use vivianne_runtime::export_bundle;
use vivianne_runtime::query::Query;

use super::App;

/// Writes thread `id` to `path`, redacted, as a Markdown transcript or a ZIP. Blocking.
///
/// # Errors
/// When the thread cannot be read or the file cannot be written.
pub fn write_export(id: &str, path: &Path, zip: bool) -> Result<(), String> {
    let query = Query::standard().map_err(|e| e.to_string())?;
    let bytes = if zip {
        let read = export_bundle::standard_reader();
        export_bundle::bundle(&query, id, Options::default(), &read)
            .map_err(|e| e.to_string())?
            .0
    } else {
        let thread = query.read_thread(id).map_err(|e| e.to_string())?;
        export_bundle::markdown(&thread, Options::default()).into_bytes()
    };
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

/// A title as a file name: letters, digits and dashes.
#[must_use]
pub fn file_stem(title: &str) -> String {
    let stem: String = title
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(60)
        .collect();
    let stem = stem
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if stem.is_empty() {
        "conversation".to_owned()
    } else {
        stem
    }
}

/// Where a save dialog starts, and what it offers to call the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportTarget {
    pub folder: String,
    pub name: String,
}

impl App {
    /// What to offer when the person asks to export a thread. `None` if it is not open.
    #[must_use]
    pub fn export_target(&self, id: &str, zip: bool) -> Option<ExportTarget> {
        let chat = self.thread(id)?;
        let folder = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map_or_else(
                || self.workspace(),
                |home| PathBuf::from(home).join("Downloads"),
            );
        Some(ExportTarget {
            folder: folder.display().to_string(),
            name: format!(
                "{}.{}",
                file_stem(&chat.title()),
                if zip { "zip" } else { "md" }
            ),
        })
    }

    /// Writes the thread where the person chose, and says in the thread how it went. Blocking.
    pub fn export(&self, id: &str, path: &Path, zip: bool) {
        let said = match write_export(id, path, zip) {
            Ok(()) => format!("Exported to {} (secrets removed).", path.display()),
            Err(why) => format!("Couldn't export: {why}"),
        };
        if let Some(chat) = self.thread(id) {
            chat.note(&said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_becomes_a_safe_file_name() {
        assert_eq!(file_stem("Fix: the/parser \\ now!"), "fix-the-parser-now");
        assert_eq!(file_stem("  ../.. "), "conversation");
        assert!(file_stem(&"x".repeat(200)).len() <= 60);
    }
}
