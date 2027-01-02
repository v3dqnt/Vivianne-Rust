//! Computer use (`agent-desktop`): seeing and operating desktop apps.

use serde::Serialize;
use vivianne_tools::computer;

use super::{Found, Shelf};

static SHELF: Shelf = Shelf::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Computer {
    pub enabled: bool,
    /// It acts on apps without asking.
    pub auto: bool,
    /// The command bar's shortcut, which works from any program.
    pub shortcut: String,
    /// Where `agent-desktop` is, once installed.
    pub program: Option<String>,
    pub release: Option<Found>,
}

#[must_use]
pub fn read() -> Computer {
    Computer {
        enabled: computer::enabled(),
        auto: computer::auto(),
        shortcut: computer::shortcut(),
        program: computer::installed_binary().map(|p| p.display().to_string()),
        release: SHELF.found(),
    }
}

/// # Errors
/// It was switched on and could not be started.
pub async fn set_enabled(on: bool) -> Result<(), String> {
    computer::set_enabled(on);
    computer::apply().await
}

pub fn set_auto(on: bool) {
    computer::set_auto(on);
}

/// Sets the command bar's shortcut (empty for the default). It takes effect the next time the bar starts.
///
/// # Errors
/// It is not a shortcut.
pub fn set_shortcut(keys: &str) -> Result<(), String> {
    computer::set_shortcut(keys)
}

/// # Errors
/// The releases could not be asked for.
pub async fn find_release() -> Result<Found, String> {
    Ok(SHELF.keep(computer::find_release().await?))
}

/// Downloads the release that was found, checks it, and says where it went. The interface asks first.
///
/// # Errors
/// No such release was shown, or the download or its check failed.
pub async fn install(version: &str) -> Result<String, String> {
    let release = SHELF.take(version)?;
    let path = computer::download(&release).await?;
    if computer::enabled() {
        computer::apply().await?;
    }
    Ok(format!("Installed at {}.", path.display()))
}

/// # Errors
/// It is not installed, or does not answer.
pub async fn check() -> Result<String, String> {
    let program = computer::installed_binary().ok_or("agent-desktop is not installed.")?;
    let status = computer::status(&program).await?;
    Ok(format!(
        "Version {} on {}, accessibility: {}.",
        status.version, status.platform, status.accessibility
    ))
}
