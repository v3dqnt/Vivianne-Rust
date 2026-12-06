//! The programs that let the agent operate others: its own browser and computer use.

pub mod browser;
pub mod computer;

use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use vivianne_tools::computer::Release;

const FIND_FIRST: &str = "Find the latest release first.";

/// A release that was found and can be installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub version: String,
    /// Its size to download, as shown: `12.3 MB`.
    pub size: String,
    /// The start of the checksum it is checked against.
    pub sha256: String,
}

#[must_use]
pub fn described(release: &Release) -> Found {
    #[allow(clippy::cast_precision_loss)]
    let megabytes = release.size as f64 / 1_048_576.0;
    Found {
        version: release.version.clone(),
        size: format!("{megabytes:.1} MB"),
        sha256: release.sha256.chars().take(12).collect(),
    }
}

/// The release found last, so what is installed is what was shown.
#[derive(Debug)]
struct Shelf(Mutex<Option<Release>>);

impl Shelf {
    const fn new() -> Self {
        Self(Mutex::new(None))
    }

    fn lock(&self) -> MutexGuard<'_, Option<Release>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn keep(&self, release: Release) -> Found {
        let found = described(&release);
        *self.lock() = Some(release);
        found
    }

    fn found(&self) -> Option<Found> {
        self.lock().as_ref().map(described)
    }

    /// The release shown as `version`.
    fn take(&self, version: &str) -> Result<Release, String> {
        self.lock()
            .clone()
            .filter(|r| r.version == version)
            .ok_or_else(|| FIND_FIRST.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_release_that_was_shown_can_be_installed() {
        let shelf = Shelf::new();
        assert!(shelf.take("1.0").is_err() && shelf.found().is_none());
        let found = shelf.keep(Release {
            version: "1.0".into(),
            size: 13_000_000,
            sha256: "0123456789abcdef".into(),
            asset: String::new(),
            url: String::new(),
        });
        assert_eq!(
            (found.size.as_str(), found.sha256.as_str()),
            ("12.4 MB", "0123456789ab")
        );
        assert!(shelf.take("1.0").is_ok());
        assert!(shelf.take("2.0").is_err());
    }
}
