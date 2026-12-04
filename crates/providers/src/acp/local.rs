//! What of an npm agent is already on this computer, and so what starts it. A turn never downloads: the
//! registry listing a newer version than the one here must not make `npx` fetch it in the middle of a message.

use std::path::{Path, PathBuf};

use serde_json::Value;

use super::install::{Receipt, bin_script, installed_receipt, receipt_for, split_package};
use super::registry::Harness;

/// The copies of one agent found here.
#[derive(Default)]
pub(super) struct Fetched {
    /// Installed under `~/.viv/agents` at the version the registry lists.
    listed: Option<Receipt>,
    /// That version is in npx's cache.
    cached: bool,
    /// Installed under `~/.viv/agents` at any version.
    installed: Option<Receipt>,
}

impl Fetched {
    pub fn look(id: &str, package: &str, npx: &NpxCache) -> Self {
        Self {
            listed: receipt_for(id, package),
            cached: npx.script(package).is_some(),
            installed: installed_receipt(id, package),
        }
    }
}

/// Points an npm agent at the best copy here: the listed version, installed or in npx's cache, else the version
/// that was installed before. With none of those it has to be set up, which is where downloading is asked for.
pub(super) fn settle(harness: &mut Harness, node: bool, found: &Fetched) {
    let installed = found
        .listed
        .as_ref()
        .or_else(|| found.installed.as_ref().filter(|_| !found.cached))
        .filter(|_| node);
    harness.ready = installed.is_some() || found.cached;
    let Some(receipt) = installed else {
        return;
    };
    "node".clone_into(&mut harness.launcher);
    harness.args = std::iter::once(receipt.script.clone())
        .chain(harness.extra.iter().cloned())
        .collect();
    harness.available = true;
    harness.managed = true;
}

// ── npx's cache ─────────────────────────────────────────────────────────────

/// npx's cache folder: `npm_config_cache`, else the platform's usual place.
fn npx_cache_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("npm_config_cache") {
        return Some(PathBuf::from(dir));
    }
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("npm-cache"))
    } else {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".npm"))
    }
}

/// What npx has fetched: the packages each folder of its cache was made for. Read once for a whole list of
/// agents, since reading it again for each takes seconds with a well-used cache.
#[derive(Default)]
pub(super) struct NpxCache(Vec<(Vec<String>, PathBuf)>);

impl NpxCache {
    pub fn here() -> Self {
        npx_cache_dir().map_or_else(Self::default, |dir| Self::read(&dir))
    }

    fn read(cache: &Path) -> Self {
        let Ok(entries) = std::fs::read_dir(cache.join("_npx")) else {
            return Self::default();
        };
        let made_for = |dir: PathBuf| {
            let manifest = manifest(&dir)?;
            let packages = manifest.pointer("/_npx/packages")?.as_array()?;
            let packages = packages
                .iter()
                .filter_map(|p| p.as_str().map(str::to_owned))
                .collect();
            Some((packages, dir))
        };
        Self(
            entries
                .flatten()
                .filter_map(|entry| made_for(entry.path()))
                .collect(),
        )
    }

    /// The script `package`'s bin points at, when npx has already fetched that exact `name@version`. Started as
    /// `node <script>` it skips npx's own launch, which on Windows runs the bin through a cmd shell that could
    /// fail to find it ("'claude-agent-acp' is not recognized") even though the package was in the cache.
    pub fn script(&self, package: &str) -> Option<PathBuf> {
        let (name, _) = split_package(package);
        self.0
            .iter()
            .filter(|(packages, _)| packages.iter().any(|p| p == package))
            .find_map(|(_, dir)| {
                let package_dir = dir.join("node_modules").join(&name);
                let bin = bin_script(&manifest(&package_dir)?, &name)?;
                Some(package_dir.join(bin)).filter(|script| script.is_file())
            })
    }
}

fn manifest(dir: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(dir.join("package.json")).ok()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed() -> Harness {
        Harness {
            id: "claude-acp".into(),
            name: "Claude Code".into(),
            description: String::new(),
            icon: None,
            available: true,
            ready: true,
            launcher: "npx".into(),
            args: vec!["-y".into(), "agent@2.0.0".into(), "--acp".into()],
            env: std::collections::HashMap::new(),
            package: Some("agent@2.0.0".into()),
            extra: vec!["--acp".into()],
            managed: false,
            download: None,
        }
    }

    fn receipt(version: &str) -> Receipt {
        Receipt {
            package: format!("agent@{version}"),
            script: format!("/agents/{version}.js"),
        }
    }

    fn settled(node: bool, found: &Fetched) -> Harness {
        let mut harness = listed();
        settle(&mut harness, node, found);
        harness
    }

    #[test]
    fn an_agent_with_no_copy_here_has_to_be_set_up_even_if_it_ran_before() {
        assert!(settled(true, &Fetched::default()).needs_setup());
    }

    #[test]
    fn the_listed_version_in_npx_s_cache_starts_without_setting_up() {
        let found = Fetched {
            cached: true,
            installed: Some(receipt("1.0.0")),
            ..Fetched::default()
        };
        let harness = settled(true, &found);
        assert!(!harness.needs_setup() && !harness.managed);
        assert_eq!(harness.launcher, "npx");
    }

    #[test]
    fn a_newer_listing_keeps_running_the_version_that_was_installed() {
        let found = Fetched {
            installed: Some(receipt("1.0.0")),
            ..Fetched::default()
        };
        let harness = settled(true, &found);
        assert!(!harness.needs_setup() && harness.managed);
        assert_eq!(
            (harness.launcher.as_str(), harness.args),
            ("node", vec!["/agents/1.0.0.js".into(), "--acp".into()])
        );
    }

    #[test]
    fn the_installed_listed_version_wins_over_npx_s_cache() {
        let found = Fetched {
            listed: Some(receipt("2.0.0")),
            cached: true,
            installed: Some(receipt("2.0.0")),
        };
        assert_eq!(settled(true, &found).args[0], "/agents/2.0.0.js");
    }

    #[test]
    fn an_installed_copy_is_no_use_without_node() {
        let found = Fetched {
            installed: Some(receipt("1.0.0")),
            ..Fetched::default()
        };
        assert!(settled(false, &found).needs_setup());
    }

    #[test]
    fn the_cached_script_is_found_for_the_exact_version_only() {
        let cache = std::env::temp_dir().join(format!("viv-npx-{}", std::process::id()));
        let entry = cache.join("_npx").join("abc");
        let package = entry.join("node_modules").join("@scope").join("agent");
        std::fs::create_dir_all(package.join("dist")).unwrap_or_default();
        std::fs::write(
            entry.join("package.json"),
            r#"{"_npx":{"packages":["@scope/agent@1.2.3"]}}"#,
        )
        .unwrap_or_default();
        std::fs::write(
            package.join("package.json"),
            r#"{"bin":{"agent":"dist/index.js"}}"#,
        )
        .unwrap_or_default();
        std::fs::write(package.join("dist").join("index.js"), "").unwrap_or_default();
        assert_eq!(
            NpxCache::read(&cache).script("@scope/agent@1.2.3"),
            Some(package.join("dist/index.js"))
        );
        assert_eq!(NpxCache::read(&cache).script("@scope/agent@9.9.9"), None);
        assert_eq!(
            NpxCache::read(&cache.join("missing")).script("@scope/agent@1.2.3"),
            None
        );
        let _ = std::fs::remove_dir_all(cache);
    }
}
