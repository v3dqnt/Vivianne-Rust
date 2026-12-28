//! The calls to Vercel Sandbox that cloud machines are made with (`cloud.rs`). Each machine is one sandbox, named after
//! it, from a saved snapshot with `viv` in it (`cloud/worker/template.py`). Nothing secret is in a command, its
//! environment or the request that makes the sandbox: a machine is told on its standard input.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use reqwest::Method;
use serde_json::{Value, json};

use crate::outside::{Outside, part};

const ADDRESS: &str = "https://api.vercel.com/";
/// How long one session may last on Vercel's Hobby plan, in minutes. Time added beyond it is refused.
pub(crate) const SESSION_MOST: u64 = 45;
/// How often what a machine is told is sent again. Sent from its first byte, so twice is once.
const TRIES: usize = 3;

/// What the operator gives: an access token, whose projects it is for, and the snapshot.
pub struct Account<'a> {
    pub token: &'a str,
    pub team: &'a str,
    pub project: &'a str,
    pub snapshot: &'a str,
}

pub(crate) struct Sandboxes {
    api: Outside,
    team: String,
    project: String,
    snapshot: String,
}

/// What came of asking.
pub(crate) enum Came {
    Yes(Value),
    /// Ask again: nobody knows what happened, or it is not ready.
    Again,
    No(u16),
}

impl Sandboxes {
    /// `address` is for a stand-in on this machine.
    pub(crate) fn new(address: Option<&str>, account: &Account) -> Result<Self, String> {
        let id = |text: &str, what: &str| {
            let text = text.trim();
            if text.is_empty() || part(text) != text {
                return Err(format!("{what} is not an id from Vercel"));
            }
            Ok(text.to_owned())
        };
        Ok(Self {
            api: Outside::new(
                address.unwrap_or(ADDRESS),
                "authorization",
                &format!("Bearer {}", account.token.trim()),
            )?,
            team: id(account.team, "HUB_SANDBOX_TEAM")?,
            project: id(account.project, "HUB_SANDBOX_PROJECT")?,
            snapshot: id(account.snapshot, "HUB_SANDBOX_SNAPSHOT")?,
        })
    }

    async fn ask(&self, method: Method, path: &str, query: &str, body: Option<&Value>) -> Came {
        let url = format!("{path}?teamId={}{query}", self.team);
        let Ok((status, said)) = self.api.ask(method, &url, &[], body).await else {
            return Came::Again;
        };
        match status {
            200..=299 => Came::Yes(said),
            500.. | 429 => Came::Again,
            _ => {
                // The path holds only ids of this service's own making and Vercel's.
                eprintln!("viv-hub: Vercel refused {path} ({status})");
                Came::No(status)
            }
        }
    }

    fn session(id: &str, rest: &str) -> String {
        format!("v2/sandboxes/sessions/{}{rest}", part(id))
    }

    fn named(&self, name: &str) -> (String, String) {
        let path = format!("v2/sandboxes/{}", part(name));
        (path, format!("&projectId={}", self.project))
    }

    /// Makes the sandbox `name`, which ends by itself after `ms`. The id of its session.
    pub(crate) async fn make(&self, name: &str, ms: u64) -> Came {
        let body = json!({
            "projectId": self.project, "name": name,
            "source": { "type": "snapshot", "snapshotId": self.snapshot },
            // It stops by itself whatever becomes of this service, and keeps no copy of its disk.
            "timeout": ms, "persistent": false, "tags": { "app": "vivianne" },
        });
        match self
            .ask(Method::POST, "v3/sandboxes", "", Some(&body))
            .await
        {
            Came::Yes(made) => id(&made["session"]["id"]),
            Came::Again => Came::Again,
            // One asked for before, whose answer was lost, has the name already.
            Came::No(status) if status != 402 => {
                let (path, project) = self.named(name);
                let query = format!("{project}&resume=false");
                match self.ask(Method::GET, &path, &query, None).await {
                    Came::Yes(found) => id(&found["sandbox"]["currentSessionId"]),
                    _ => Came::No(status),
                }
            }
            no @ Came::No(_) => no,
        }
    }

    /// Its session's state, as a word.
    pub(crate) async fn state(&self, session: &str) -> Came {
        let path = Self::session(session, "");
        match self.ask(Method::GET, &path, "", None).await {
            Came::Yes(found) => Came::Yes(found["session"]["status"].clone()),
            other => other,
        }
    }

    /// Starts `viv` on it and writes `setup` to its standard input. `No` when it was surely not told.
    pub(crate) async fn start(&self, session: &str, setup: &str) -> Came {
        // The sandbox's user is handed capabilities, and `bwrap` refuses to start with any. It also has `sudo`, which
        // nothing `viv` starts may use: that would read the keys out of its memory.
        let body = json!({
            "command": "/usr/bin/setpriv",
            "args": ["--no-new-privs", "--inh-caps=-all", "--ambient-caps=-all", "/usr/local/bin/viv", "work", "--cloud", "--setup"],
            "attachStdin": true, "wait": false,
        });
        let path = Self::session(session, "/cmd");
        let command = match self.ask(Method::POST, &path, "", Some(&body)).await {
            Came::Yes(said) => said["command"]["id"].as_str().map(str::to_owned),
            // Whether it started is not known, and without its id it cannot be told anything.
            _ => None,
        };
        let Some(command) = command else {
            return Came::No(0);
        };
        let path = format!("{path}/{}/stdin", part(&command));
        let body = json!({ "data": STANDARD.encode(setup), "offset": 0, "close": true });
        let mut lost = false;
        for _ in 0..TRIES {
            match self.ask(Method::POST, &path, "", Some(&body)).await {
                Came::Again => lost = true,
                // It had it all, and its input is closed.
                Came::No(404) if lost => return Came::Yes(Value::Null),
                other => return other,
            }
        }
        Came::Again
    }

    /// `ms` more than it had.
    pub(crate) async fn extend(&self, session: &str, ms: u64) {
        let path = Self::session(session, "/extend-timeout");
        self.ask(Method::POST, &path, "", Some(&json!({ "duration": ms })))
            .await;
    }

    pub(crate) async fn delete(&self, name: &str) {
        let (path, project) = self.named(name);
        // One that could not be deleted stops when its time is up.
        self.ask(Method::DELETE, &path, &project, None).await;
    }
}

fn id(found: &Value) -> Came {
    match found.as_str() {
        Some(id) if !id.is_empty() => Came::Yes(json!(id)),
        _ => Came::No(0),
    }
}

impl std::fmt::Debug for Account<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Account")
    }
}
