//! The agent's own browser (`agent-browser`), apart from the person's.

use serde::Serialize;
use vivianne_tools::browser;

use super::{Found, Shelf};

static SHELF: Shelf = Shelf::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools)] // each is a switch on the page
pub struct Browser {
    pub enabled: bool,
    /// It acts on pages without asking.
    pub auto: bool,
    /// Its window is shown.
    pub headed: bool,
    /// Separated by commas; empty means any site.
    pub allowed_domains: String,
    /// Where `agent-browser` is, once installed.
    pub program: Option<String>,
    /// The Chrome or Edge it would drive.
    pub browser: Option<String>,
    pub release: Option<Found>,
    /// It works in the person's own browser, through the extension.
    pub yours: bool,
    /// Which of their browsers it starts; empty means the first of `browsers`.
    pub chosen: String,
    /// Their browsers it can start.
    pub browsers: Vec<&'static str>,
    /// Their browsers whose extension is connected now.
    pub connected: Vec<String>,
    /// The folder they load the extension from.
    pub extension: String,
}

#[must_use]
pub fn read() -> Browser {
    let setting = browser::setting();
    Browser {
        enabled: setting.enabled,
        auto: setting.auto,
        headed: setting.headed,
        allowed_domains: setting.allowed_domains,
        program: browser::installed_binary().map(|p| p.display().to_string()),
        browser: browser::system_browser().map(|p| p.display().to_string()),
        release: SHELF.found(),
        yours: setting.yours,
        chosen: setting.browser,
        browsers: browser::extension::browsers(),
        connected: browser::extension::connected_browsers(),
        extension: browser::extension::folder().display().to_string(),
    }
}

/// # Errors
/// It was switched on and could not be started.
pub async fn set_enabled(on: bool) -> Result<(), String> {
    browser::update(|s| s.enabled = on);
    browser::apply().await
}

pub fn set_auto(on: bool) {
    browser::update(|s| s.auto = on);
}

/// # Errors
/// It could not be restarted.
pub async fn set_headed(on: bool) -> Result<(), String> {
    browser::update(|s| s.headed = on);
    browser::apply().await
}

/// # Errors
/// It could not be restarted.
pub async fn set_allowed_domains(domains: &str) -> Result<(), String> {
    let domains = domains.trim().to_owned();
    browser::update(|s| s.allowed_domains = domains);
    browser::apply().await
}

/// Works in the person's own browser, or goes back to Vivianne's.
///
/// # Errors
/// The extension could not be written or waited for, or the browser could not be restarted.
pub async fn set_yours(on: bool) -> Result<(), String> {
    if on {
        browser::extension::listen().await?;
    }
    browser::update(|s| s.yours = on);
    browser::apply().await
}

/// Which of the person's browsers to start.
pub fn choose(name: &str) {
    let name = name.to_owned();
    browser::update(|s| s.browser = name);
}

/// # Errors
/// The releases could not be asked for.
pub async fn find_release() -> Result<Found, String> {
    Ok(SHELF.keep(browser::find_release().await?))
}

/// Downloads the release that was found, checks it, and says where it went. The interface asks first.
///
/// # Errors
/// No such release was shown, or the download or its check failed.
pub async fn install(version: &str) -> Result<String, String> {
    let release = SHELF.take(version)?;
    let path = browser::download(&release).await?;
    if browser::enabled() {
        browser::apply().await?;
    }
    Ok(format!("Installed at {}.", path.display()))
}

/// # Errors
/// It is not installed, or does not answer.
pub async fn check() -> Result<String, String> {
    let program = browser::installed_binary().ok_or("agent-browser is not installed.")?;
    browser::status(&program).await
}
