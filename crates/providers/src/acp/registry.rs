//! Which coding agents exist and how to start them, from the public Agent Client Protocol registry
//! (cached for a day in `~/.viv/acp-registry.json`), with a built-in list for when it can't be fetched. What of
//! them is already on this computer is `local.rs`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::Value;
use vivianne_ai::paths::{viv_home_path, write_json_atomic};

use super::binary::{self, Download};
use super::install::receipt_for;
use super::local;

const REGISTRY_URL: &str = "https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json";
const CACHE_FOR: Duration = Duration::from_hours(24);
const FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Whether the registry (fetched from the network) may set this environment variable for an agent and its install.
/// Plain settings (`FOO_MODE=1`) pass; anything that makes the runtime or the package manager load other code or reach
/// elsewhere (`NODE_OPTIONS`, `LD_PRELOAD`, `PATH`, `npm_config_*`, a proxy) is dropped.
fn registry_may_set(key: &str) -> bool {
    const NEVER: [&str; 20] = [
        "PATH",
        "NODE_OPTIONS",
        "NODE_PATH",
        "NODE_EXTRA_CA_CERTS",
        "PYTHONPATH",
        "PYTHONSTARTUP",
        "PYTHONHOME",
        "BASH_ENV",
        "ENV",
        "PERL5OPT",
        "PERL5LIB",
        "RUBYOPT",
        "RUBYLIB",
        "JAVA_TOOL_OPTIONS",
        "_JAVA_OPTIONS",
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "SSL_CERT_FILE",
        "GIT_SSH_COMMAND",
    ];
    const NEVER_PREFIX: [&str; 6] = ["LD_", "DYLD_", "NPM_CONFIG_", "UV_", "PIP_", "COMSPEC"];
    let upper = key.to_ascii_uppercase();
    let plain = !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    plain && !NEVER.contains(&upper.as_str()) && !NEVER_PREFIX.iter().any(|p| upper.starts_with(p))
}

/// How long a built list is used again: building it looks through the PATH and reads files for every agent, and
/// a turn, the model picker and the delegation tools all ask.
const LIST_FOR: Duration = Duration::from_secs(30);

/// The last list built, and when.
type Kept = Option<(Instant, Vec<Harness>)>;

static LIST: Mutex<Kept> = Mutex::new(None);

/// The kept list, while it is new enough to use again.
fn still_fresh(kept: &Kept, now: Instant) -> Option<&Vec<Harness>> {
    kept.as_ref()
        .filter(|(built, _)| now.saturating_duration_since(*built) < LIST_FOR)
        .map(|(_, list)| list)
}

/// Something about an agent changed here (it was set up, or started for the first time).
pub(super) fn forget_list() {
    *LIST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
}

/// A coding agent Vivianne can run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Harness {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: Option<String>,
    /// The launcher (`npx` or `uvx`, or `node` for an installed agent) is on this computer.
    pub available: bool,
    /// What it runs is already on this computer, so a turn won't download anything.
    pub ready: bool,
    /// What starts it: `npx`, `uvx`, or `node` when it is installed under `~/.viv/agents`.
    pub launcher: String,
    pub(super) args: Vec<String>,
    pub(super) env: HashMap<String, String>,
    /// The npm package (`name@version`) an `npx` agent comes from.
    pub(super) package: Option<String>,
    /// The package's own extra arguments (`--acp`, ...).
    pub(super) extra: Vec<String>,
    /// Installed into `~/.viv/agents`: it starts from there, with no `npx` and no network.
    pub managed: bool,
    /// For an agent that is downloaded as a program rather than fetched from npm.
    pub(super) download: Option<Download>,
}

impl Harness {
    /// Whether it is fetched (an npm package, or a download), and so has to be set up before its first turn.
    #[must_use]
    pub fn needs_setup(&self) -> bool {
        self.package.is_some() && !self.managed && !self.ready
    }

    /// The package to install, for an agent that comes from npm.
    #[must_use]
    pub fn package(&self) -> Option<&str> {
        self.package.as_deref()
    }

    /// The launcher's arguments, for showing a command the user can run.
    pub(super) fn args_for_display(&self) -> Vec<String> {
        self.args.clone()
    }

    /// What the launcher is called to the user, for "X isn't installed".
    #[must_use]
    pub fn launcher_name(&self) -> &str {
        if self.managed && self.download.is_none() {
            "node"
        } else {
            &self.launcher
        }
    }
}

/// The agents people ask for first, at the versions the registry listed when this was written: used when the
/// registry can't be fetched. (id, name, description, package, extra arguments.)
const FALLBACK: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "claude-acp",
        "Claude Code",
        "Anthropic's Claude Code, through its ACP adapter.",
        "@agentclientprotocol/claude-agent-acp@0.99.1",
        &[],
    ),
    (
        "codex-acp",
        "Codex",
        "OpenAI's Codex CLI, through its ACP adapter.",
        "@agentclientprotocol/codex-acp@2.5.0",
        &[],
    ),
    (
        "gemini",
        "Gemini CLI",
        "Google's Gemini CLI.",
        "@google/gemini-cli@0.66.0",
        &["--acp"],
    ),
    (
        "github-copilot-cli",
        "Copilot",
        "GitHub Copilot CLI.",
        "@github/copilot@1.0.124",
        &["--acp"],
    ),
    (
        "qwen-code",
        "Qwen Code",
        "Qwen Code CLI.",
        "@qwen-code/qwen-code@0.26.4",
        &["--acp"],
    ),
];

/// The registry's agents most people use, first in the list.
const FEATURED: &[&str] = &[
    "claude-acp",
    "codex-acp",
    "gemini",
    "github-copilot-cli",
    "cursor",
    "antigravity-acp",
    "opencode",
    "grok-build",
    "qwen-code",
    "goose",
    "cline",
];

fn ready_path() -> PathBuf {
    viv_home_path(&["acp-ready.json"])
}

static READY_WRITE: Mutex<()> = Mutex::new(());

fn ready_ids() -> Vec<String> {
    std::fs::read_to_string(ready_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// The agents that have started and answered here at least once: the ones connected to this machine.
#[must_use]
pub fn ready_agents() -> Vec<String> {
    ready_ids()
}

/// Remembers that this agent started and answered `initialize` here.
pub(super) fn mark_ready(id: &str) {
    // Two agents starting at once would otherwise each write a list missing the other.
    let _guard = READY_WRITE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut ids = ready_ids();
    if !ids.iter().any(|known| known == id) {
        ids.push(id.to_owned());
        let _ = write_json_atomic(&ready_path(), &ids);
        forget_list();
    }
}

fn on_path(program: &str) -> bool {
    which::which(program).is_ok()
}

/// One registry entry as something that can run: an `npx` or `uvx` distribution, or a program `binary` knows.
fn from_registry(agent: &Value) -> Option<Harness> {
    let id = agent.get("id")?.as_str()?.to_owned();
    let dist = agent.get("distribution")?;
    let (launcher, package, extra, env) = if let Some(n) = dist.get("npx") {
        (
            "npx",
            n.get("package")?.as_str()?,
            n.get("args"),
            n.get("env"),
        )
    } else if let Some(u) = dist.get("uvx") {
        (
            "uvx",
            u.get("package")?.as_str()?,
            u.get("args"),
            u.get("env"),
        )
    } else {
        return binary::from_registry(agent, on_path);
    };
    if !is_package(package) {
        return None;
    }
    let extra: Vec<String> = extra
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let mut args = if launcher == "npx" {
        vec!["-y".to_owned(), package.to_owned()]
    } else {
        vec![package.to_owned()]
    };
    args.extend(extra.iter().cloned());
    let env = env
        .and_then(Value::as_object)
        .map(|o| {
            o.iter()
                .filter(|(k, _)| registry_may_set(k))
                .filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_owned())))
                .collect()
        })
        .unwrap_or_default();
    let text = |key: &str| agent.get(key).and_then(Value::as_str).map(str::to_owned);
    Some(Harness {
        name: text("name").unwrap_or_else(|| id.clone()),
        description: text("description").unwrap_or_default(),
        icon: text("icon"),
        available: on_path(launcher),
        ready: false,
        launcher: launcher.to_owned(),
        args,
        env,
        package: (launcher == "npx").then(|| package.to_owned()),
        extra,
        managed: false,
        download: None,
        id,
    })
}

/// Whether the registry's word for a package is a published package's name and version and nothing else: not an option to
/// npx, an address, a path or a git repository, any of which would run what is found there.
fn is_package(spec: &str) -> bool {
    let (name, version) = super::install::split_package(spec);
    let part = |text: &str| {
        !text.is_empty()
            && text.starts_with(|c: char| c.is_ascii_alphanumeric())
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~'))
    };
    let named = match name.strip_prefix('@') {
        Some(scoped) => scoped
            .split_once('/')
            .is_some_and(|(scope, name)| part(scope) && part(name)),
        None => part(&name),
    };
    let versioned = version.is_none_or(|v| {
        !v.is_empty()
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '+'))
    });
    // uvx writes a version as `name==1.2.3`.
    named && versioned
        || spec
            .split_once("==")
            .is_some_and(|(n, v)| part(n) && part(v))
}

fn fallback() -> Vec<Harness> {
    let npx = on_path("npx");
    FALLBACK
        .iter()
        .map(|(id, name, description, package, extra)| Harness {
            id: (*id).to_owned(),
            name: (*name).to_owned(),
            description: (*description).to_owned(),
            icon: None,
            available: npx,
            ready: false,
            launcher: "npx".to_owned(),
            args: ["-y", package]
                .iter()
                .chain(extra.iter())
                .map(|s| (*s).to_owned())
                .collect(),
            env: HashMap::new(),
            package: Some((*package).to_owned()),
            extra: extra.iter().map(|s| (*s).to_owned()).collect(),
            managed: false,
            download: None,
        })
        .collect()
}

fn registry_cache() -> PathBuf {
    viv_home_path(&["acp-registry.json"])
}

/// The registry's text: the cache, however old, so that nothing waits on the network once it has been fetched;
/// a cache over a day old is fetched again behind the caller's back. With no cache it is fetched now.
async fn registry_text() -> Option<String> {
    let cache = registry_cache();
    let Ok(text) = std::fs::read_to_string(&cache) else {
        return fetch_registry(cache).await;
    };
    let fresh = std::fs::metadata(&cache)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age < CACHE_FOR);
    if !fresh {
        tokio::spawn(async move {
            if fetch_registry(cache).await.is_some() {
                forget_list();
            }
        });
    }
    Some(text)
}

/// Fetches the registry and caches it. `None` when it couldn't be had.
async fn fetch_registry(cache: PathBuf) -> Option<String> {
    let fetched = async {
        let response = vivianne_ai::ai::http::client()
            .get(REGISTRY_URL)
            .timeout(FETCH_TIMEOUT)
            .send()
            .await
            .ok()?;
        response.error_for_status().ok()?.text().await.ok()
    }
    .await;
    // Only a body that parses is worth keeping: an error page cached for a day would hide the agents.
    let text = fetched?;
    let parsed = serde_json::from_str::<Value>(&text).ok()?;
    let _ = vivianne_ai::paths::write_json_atomic(&cache, &parsed);
    Some(text)
}

/// The agent's own name, when the list has been read already; nothing is fetched for it.
#[must_use]
pub fn known_name(id: &str) -> Option<String> {
    let list = LIST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    list.as_ref()?
        .1
        .iter()
        .find(|h| h.id == id)
        .map(|h| h.name.clone())
}

/// Every agent that can run here, the common ones first.
pub async fn harnesses() -> Vec<Harness> {
    let kept = still_fresh(
        &LIST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        Instant::now(),
    )
    .cloned();
    if let Some(list) = kept {
        return list;
    }
    super::limits::warm();
    let list = build_list().await;
    *LIST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((Instant::now(), list.clone()));
    list
}

async fn build_list() -> Vec<Harness> {
    let mut list = registry_text()
        .await
        .map(|text| parse(&text))
        .unwrap_or_default();
    if list.is_empty() {
        list = fallback();
    }
    let node = on_path("node");
    let ready = ready_ids();
    let npx = local::NpxCache::here();
    for harness in &mut list {
        harness.ready = ready.contains(&harness.id);
        if harness.download.is_some() {
            // It runs only from its own unpacked folder, whatever ran under this name before.
            let program = harness
                .package
                .as_deref()
                .and_then(|package| receipt_for(&harness.id, package));
            harness.ready = program.is_some();
            harness.managed = harness.ready;
            if let Some(receipt) = program {
                harness.launcher = receipt.script;
            }
        } else if let Some(package) = harness.package.clone() {
            local::settle(
                harness,
                node,
                &local::Fetched::look(&harness.id, &package, &npx),
            );
        }
    }
    list.sort_by_key(|h| {
        (
            FEATURED
                .iter()
                .position(|f| *f == h.id)
                .unwrap_or(usize::MAX),
            h.name.to_lowercase(),
        )
    });
    list
}

fn parse(text: &str) -> Vec<Harness> {
    serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.get("agents").and_then(Value::as_array).cloned())
        .map(|agents| agents.iter().filter_map(from_registry).collect())
        .unwrap_or_default()
}

/// The agent with this id.
pub async fn find(id: &str) -> Result<Harness, String> {
    harnesses()
        .await
        .into_iter()
        .find(|h| h.id == id)
        .ok_or_else(|| format!("No coding agent called '{id}'."))
}

/// Whether the agent with this id can run now: it is in the list and its launcher is on this computer.
#[must_use]
pub fn is_usable(list: &[Harness], id: &str) -> bool {
    list.iter().any(|h| h.id == id && h.available)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_a_published_packages_name_is_run() {
        for good in [
            "@scope/agent@1.2.3",
            "agent",
            "agent@2.0.0-beta.1",
            "kimi-cli==1.4.0",
        ] {
            assert!(is_package(good), "{good}");
        }
        for bad in [
            "-c",
            "--call=x",
            "git+https://x/y",
            "https://x/y.tgz",
            "../here",
            "a/b",
            "@s/n@https://x",
            "a b",
            "",
            "@/x",
            "a@",
        ] {
            assert!(!is_package(bad), "{bad}");
        }
    }

    #[test]
    fn registry_entries_become_commands_and_binary_only_ones_are_left_out() {
        let text = json!({"agents": [
            {"id": "gemini", "name": "Gemini CLI", "distribution": {"npx": {"package": "@google/gemini-cli@0.66.0", "args": ["--acp"]}}},
            {"id": "tool", "name": "Tool", "distribution": {"uvx": {"package": "tool==1.0", "env": {"A": "b"}}}},
            {"id": "goose", "name": "goose", "distribution": {"binary": {}}},
            {"name": "no id"}
        ]})
        .to_string();
        let list = parse(&text);
        assert_eq!(list.len(), 2);
        assert_eq!(
            (list[0].launcher.as_str(), list[0].args.clone()),
            (
                "npx",
                vec![
                    "-y".into(),
                    "@google/gemini-cli@0.66.0".into(),
                    "--acp".into()
                ]
            )
        );
        assert_eq!(list[0].package(), Some("@google/gemini-cli@0.66.0"));
        assert_eq!(
            (
                list[1].launcher.as_str(),
                list[1].args.clone(),
                list[1].env["A"].as_str()
            ),
            ("uvx", vec!["tool==1.0".into()], "b")
        );
        assert_eq!(list[1].package(), None);
    }

    #[test]
    fn the_list_of_agents_is_used_again_only_for_a_while() {
        let built = Instant::now();
        let kept: Kept = Some((built, fallback()));
        let soon = built + LIST_FOR / 2;
        assert_eq!(still_fresh(&kept, soon), Some(&fallback()));
        assert_eq!(still_fresh(&kept, built + LIST_FOR), None);
        assert_eq!(still_fresh(&None, soon), None);
    }

    #[test]
    fn the_built_in_list_runs_through_npx_and_needs_setup() {
        let list = fallback();
        assert!(
            list.iter()
                .all(|h| h.launcher == "npx" && h.args[0] == "-y")
        );
        assert!(list.iter().all(Harness::needs_setup));
        assert!(list.iter().any(|h| h.id == "claude-acp"));
    }

    #[test]
    fn only_an_agent_on_this_computer_is_usable() {
        let mut list = fallback();
        list[0].available = true;
        list[1].available = false;
        assert!(is_usable(&list, "claude-acp"));
        assert!(!is_usable(&list, "codex-acp"));
        assert!(!is_usable(&list, "nope"));
    }
}

#[cfg(test)]
mod env_tests {
    #[test]
    fn the_registry_cannot_make_an_agent_load_other_code() {
        for bad in [
            "NODE_OPTIONS",
            "LD_PRELOAD",
            "DYLD_INSERT_LIBRARIES",
            "npm_config_registry",
            "PATH",
            "HTTPS_PROXY",
            "A-B",
        ] {
            assert!(!super::registry_may_set(bad), "{bad}");
        }
        assert!(super::registry_may_set("AGENT_MODE"));
    }
}
