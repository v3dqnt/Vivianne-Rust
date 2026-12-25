//! What the person allowed each micro-app: `<home>/apps/grants.json`.
//!
//! The rules are pure functions over [`Grants`] (R7.2); only [`Grants::load`] and [`Grants::save`] touch the disk. The
//! token an app proves itself with is never stored, only its SHA-256.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::wire::Status;
use crate::{Capability, Manifest};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppGrant {
    pub name: String,
    pub version: String,
    pub token_sha256: String,
    pub status: Status,
    /// What the app's manifest declared, last time it connected.
    pub requested: Vec<Capability>,
    /// What the person granted. Never more than `requested`.
    pub granted: Vec<Capability>,
    /// Folders the app's sessions may work in.
    #[serde(default)]
    pub projects: Vec<String>,
    /// Model tokens (in and out) the app may spend a day; `None` is [`DEFAULT_DAILY_TOKENS`] (ADR 0013, guardrail 4).
    #[serde(default)]
    pub daily_tokens: Option<u64>,
    /// The day (days since 1970, UTC) `spent_tokens` counts.
    #[serde(default)]
    pub spent_day: u64,
    #[serde(default)]
    pub spent_tokens: u64,
    /// The icon its manifest named, last time it connected.
    #[serde(default)]
    pub icon: Option<String>,
}

/// The most a million tokens (in or out) cost on any model Vivianne offers, in US dollars: the rate a money cap uses.
pub const WORST_USD_PER_MTOK: f64 = 75.0;

/// What an app may spend a day when the person set nothing.
pub const DEFAULT_DAILY_TOKENS: u64 = 100_000;

/// Today, as days since 1970 (UTC).
#[must_use]
pub fn today() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400)
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grants {
    #[serde(default)]
    pub apps: BTreeMap<String, AppGrant>,
}

/// How a `hello` ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HelloOutcome {
    /// Never seen: recorded as pending, and this new token goes back to the app.
    Paired { token: String },
    /// Known and the token matches.
    Known,
    /// Known, and the token is missing or wrong.
    Refused,
}

/// Bytes as lowercase hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

#[must_use]
pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    hex(&digest)
}

/// The code an app shows the person, from its token's hash (`ABCD-1234`). The app can work it out from its own
/// token; another program that claimed the id has a different one.
#[must_use]
pub fn pairing_code(token_sha256: &str) -> String {
    let head: String = token_sha256
        .chars()
        .take(8)
        .collect::<String>()
        .to_ascii_uppercase();
    format!(
        "{}-{}",
        &head[..4.min(head.len())],
        &head[4.min(head.len())..]
    )
}

/// The pairing code of `id`, as [`pairing_code`] gives it (for tests and tools that hold the grants).
#[must_use]
pub fn code_of(grants: &Grants, id: &str) -> String {
    grants
        .apps
        .get(id)
        .map(|a| pairing_code(&a.token_sha256))
        .unwrap_or_default()
}

/// Comparison that takes the same time wherever the strings differ.
pub(crate) fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// An app id is the name it is listed and approved under: short, lowercase, no path characters.
#[must_use]
pub fn id_ok(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
        && !id.starts_with('.')
}

fn rand_bytes() -> [u8; 8] {
    use rand::RngCore as _;
    let mut b = [0u8; 8];
    rand::rng().fill_bytes(&mut b);
    b
}

/// `apps/grants.lock`, held while the grants are changed. It holds its owner's random id: only the owner deletes it,
/// and the owner checks it still holds it before saving. A lock left by a crashed process is taken over after 10 s by
/// renaming it away, which only one of several waiting processes can do.
struct Lock {
    path: PathBuf,
    owner: String,
}

impl Lock {
    fn take(home: &Path) -> Result<Self, String> {
        use std::io::Write as _;
        let dir = home.join("apps");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("grants.lock");
        let owner = hex(&rand_bytes());
        for _ in 0..300 {
            match std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
            {
                Ok(mut file) => {
                    file.write_all(owner.as_bytes())
                        .map_err(|e| format!("apps/grants.lock: {e}"))?;
                    return Ok(Self { path, owner });
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let stale = std::fs::metadata(&path)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.elapsed().ok())
                        .is_some_and(|age| age > std::time::Duration::from_secs(10));
                    if stale {
                        // Renamed to a name of our own: of several takers only one rename succeeds; the rest retry.
                        let away = dir.join(format!("grants.lock.{owner}.stale"));
                        if std::fs::rename(&path, &away).is_ok() {
                            let _ = std::fs::remove_file(&away);
                        }
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                }
                Err(e) => return Err(format!("apps/grants.lock: {e}")),
            }
        }
        Err("apps/grants.lock: another Vivianne is changing the app grants".to_owned())
    }

    /// Whether the lock on disk is still this one (it is not if it was taken over while this process stalled).
    fn still_held(&self) -> bool {
        std::fs::read_to_string(&self.path).is_ok_and(|text| text == self.owner)
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if self.still_held() {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// `path` without Windows' `\\?\` verbatim prefix, as the rest of Vivianne writes folders (a canonical path on Windows
/// has it; shells and saved conversations do not).
#[must_use]
pub fn plain_path(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => path,
    }
}

impl Grants {
    #[must_use]
    pub fn path(home: &Path) -> PathBuf {
        home.join("apps").join("grants.json")
    }

    /// A missing file is no apps. A broken one is refused rather than read as empty, so nothing is silently forgotten.
    pub fn load(home: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(Self::path(home)) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| format!("apps/grants.json: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("apps/grants.json: {e}")),
        }
    }

    /// Writes the whole file. Use [`Grants::update`] to change it: a bare load and save can undo a change another
    /// process made in between (a `disable` lost to an app's `hello`).
    pub fn save(&self, home: &Path) -> Result<(), String> {
        let path = Self::path(home);
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        // A name of its own, so two writers never share a half-written file.
        let tmp = path.with_extension(format!(
            "json.{}.{}.tmp",
            std::process::id(),
            hex(&rand_bytes())
        ));
        std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })
    }

    /// Loads, changes and saves under `apps/grants.lock`, so the server and `viv apps` never overwrite each other.
    /// `change` returns whether it changed anything; nothing is written when it did not.
    pub fn update<T>(
        home: &Path,
        change: impl FnOnce(&mut Self) -> Result<(T, bool), String>,
    ) -> Result<T, String> {
        let lock = Lock::take(home)?;
        let mut grants = Self::load(home)?;
        let (value, changed) = change(&mut grants)?;
        if changed && !lock.still_held() {
            return Err(
                "apps/grants.lock was taken over while this change waited; nothing was saved"
                    .to_owned(),
            );
        }
        if changed {
            grants.save(home)?;
        }
        Ok(value)
    }

    /// The rule for `hello`. `new_token` is used only when the app is new.
    pub fn hello(
        &mut self,
        manifest: &Manifest,
        token: Option<&str>,
        new_token: &str,
    ) -> HelloOutcome {
        match self.apps.get_mut(&manifest.id) {
            None => {
                let mut requested = manifest.capabilities.clone();
                requested.sort_by_key(|c| *c as u8);
                requested.dedup();
                self.apps.insert(
                    manifest.id.clone(),
                    AppGrant {
                        name: manifest.name.clone(),
                        version: manifest.version.clone(),
                        token_sha256: hash_token(new_token),
                        status: Status::Pending,
                        requested,
                        granted: Vec::new(),
                        projects: Vec::new(),
                        daily_tokens: None,
                        spent_day: 0,
                        spent_tokens: 0,
                        icon: crate::clean_icon(manifest.icon.as_deref()),
                    },
                );
                HelloOutcome::Paired {
                    token: new_token.to_owned(),
                }
            }
            Some(app) => match token {
                Some(t) if same(&hash_token(t), &app.token_sha256) => {
                    // A new manifest may declare more; that is recorded but never granted by itself (R4.3).
                    let mut requested = manifest.capabilities.clone();
                    requested.sort_by_key(|c| *c as u8);
                    requested.dedup();
                    app.granted.retain(|c| requested.contains(c));
                    app.requested = requested;
                    app.version.clone_from(&manifest.version);
                    app.icon = crate::clean_icon(manifest.icon.as_deref());
                    HelloOutcome::Known
                }
                _ => HelloOutcome::Refused,
            },
        }
    }

    /// The person approves an app: every declared capability except the sensitive ones, which need `extra`.
    /// Approves `id`. An app not yet approved (new, or switched off) needs the `code` the app itself shows
    /// ([`pairing_code`]): any program can claim an unused id first, and only the real app knows its own code.
    pub fn approve(
        &mut self,
        id: &str,
        extra: &[Capability],
        projects: &[String],
        code: Option<&str>,
    ) -> Result<(), String> {
        let app = self
            .apps
            .get_mut(id)
            .ok_or_else(|| format!("no app called {id}"))?;
        if app.status != Status::Approved {
            let given: String = code
                .unwrap_or_default()
                .chars()
                .filter(char::is_ascii_alphanumeric)
                .collect::<String>()
                .to_ascii_lowercase();
            if !same(&given, &app.token_sha256[..8.min(app.token_sha256.len())]) || given.is_empty()
            {
                return Err(format!(
                    "{id}: the pairing code does not match. Approve with --code and the code {id} itself shows; a different code means another program claimed this id."
                ));
            }
        }
        for c in extra {
            if !app.requested.contains(c) {
                return Err(format!("{id} did not ask for {}", c.wire_name()));
            }
        }
        app.granted = app
            .requested
            .iter()
            .copied()
            .filter(|c| !c.is_sensitive() || extra.contains(c))
            .collect();
        for p in projects {
            if !app.projects.contains(p) {
                app.projects.push(p.clone());
            }
        }
        app.status = Status::Approved;
        Ok(())
    }

    /// The kill switch. The app stays listed so it cannot pair again under the same name without the person.
    pub fn disable(&mut self, id: &str) -> Result<(), String> {
        let app = self
            .apps
            .get_mut(id)
            .ok_or_else(|| format!("no app called {id}"))?;
        app.status = Status::Disabled;
        Ok(())
    }

    /// Forget the app entirely; it must pair again and be approved again.
    pub fn revoke(&mut self, id: &str) -> Result<(), String> {
        self.apps
            .remove(id)
            .map(|_| ())
            .ok_or_else(|| format!("no app called {id}"))
    }

    #[must_use]
    pub fn allows(&self, id: &str, cap: Capability) -> bool {
        self.apps
            .get(id)
            .is_some_and(|a| a.status == Status::Approved && a.granted.contains(&cap))
    }

    /// Whether `workspace` is one of the app's folders. Paths are compared as given, after `canonicalize` by the caller.
    #[must_use]
    pub fn allows_workspace(&self, id: &str, workspace: &str) -> bool {
        self.apps.get(id).is_some_and(|a| {
            a.status == Status::Approved && a.projects.iter().any(|p| p == workspace)
        })
    }

    #[must_use]
    pub fn status(&self, id: &str) -> Option<Status> {
        self.apps.get(id).map(|a| a.status)
    }

    /// Tokens `id` may still spend on `day`.
    #[must_use]
    pub fn tokens_left(&self, id: &str, day: u64) -> u64 {
        self.apps.get(id).map_or(0, |a| {
            let cap = a.daily_tokens.unwrap_or(DEFAULT_DAILY_TOKENS);
            let spent = if a.spent_day == day {
                a.spent_tokens
            } else {
                0
            };
            cap.saturating_sub(spent)
        })
    }

    /// Counts `tokens` spent by `id` on `day`.
    pub fn spend(&mut self, id: &str, day: u64, tokens: u64) {
        if let Some(a) = self.apps.get_mut(id) {
            if a.spent_day != day {
                a.spent_day = day;
                a.spent_tokens = 0;
            }
            a.spent_tokens = a.spent_tokens.saturating_add(tokens);
        }
    }

    /// Replaces a `reserved` amount counted on `day` with what was really `used`.
    pub fn settle(&mut self, id: &str, day: u64, reserved: u64, used: u64) {
        if let Some(a) = self.apps.get_mut(id)
            && a.spent_day == day
        {
            a.spent_tokens = a.spent_tokens.saturating_sub(reserved).saturating_add(used);
        }
    }

    /// Sets what `id` may spend a day in money: a token ceiling that no model can cost more than `usd` at
    /// ([`WORST_USD_PER_MTOK`] a million tokens, the dearest output price), so the dollars are never exceeded. Never
    /// raises an allowance that is already lower.
    pub fn set_daily_usd(&mut self, id: &str, usd: f64) -> Result<(), String> {
        if !usd.is_finite() || usd <= 0.0 {
            return Err("--daily-usd must be above zero".to_owned());
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        // Above zero and finite, checked.
        let tokens = (usd * 1_000_000.0 / WORST_USD_PER_MTOK) as u64;
        let a = self
            .apps
            .get_mut(id)
            .ok_or_else(|| format!("no app called {id}"))?;
        a.daily_tokens = Some(a.daily_tokens.map_or(tokens, |t| t.min(tokens)));
        Ok(())
    }

    /// Sets what `id` may spend a day.
    pub fn set_daily_tokens(&mut self, id: &str, tokens: u64) -> Result<(), String> {
        let a = self
            .apps
            .get_mut(id)
            .ok_or_else(|| format!("no app called {id}"))?;
        a.daily_tokens = Some(tokens);
        Ok(())
    }
}

#[cfg(test)]
#[path = "grants_tests.rs"]
mod tests;
