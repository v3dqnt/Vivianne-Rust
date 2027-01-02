//! Other apps (mail, calendars, documents) for whoever is signed in, through Composio with this service's project key:
//! `/v1/apps`. Each person is a user of their own there, under a name made here from who is signed in, never one that
//! was sent. Composio itself refuses what a session's rights leave out: `look` only reads, `act` does all but delete,
//! `all` runs what the person said yes to.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::answer::Incoming;
use crate::api::{Response, failure};
use crate::backend::Backend;
use crate::outside::{Outside, part};
use crate::page_answer::blocking;
use crate::signin::SignIns;
use crate::slim::slim;
use crate::uses::{Most, take};

const ADDRESS: &str = "https://backend.composio.dev";
const SESSIONS: &str = "/api/v3.1/tool_router/session";
const ACCOUNTS: &str = "/api/v3.1/connected_accounts";
/// Calls that reach Composio.
const A_DAY: Most = Most {
    each: 500,
    all: 20_000,
};
/// `ToolTagNotAllowed`: the session's rights leave this tool out.
const NOT_ALLOWED: u64 = 4328;
const MOST_ARGS: usize = 256 * 1024;
const MOST_TEXT: usize = 12_000;
const MOST_FOUND: usize = 20_000;
/// ponytail: all forgotten at once when full; they are made again in one call each.
const MOST_SESSIONS: usize = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Right {
    Look,
    Act,
    All,
}

pub struct Apps {
    composio: Outside,
    sessions: Mutex<HashMap<(String, Right), String>>,
}

impl std::fmt::Debug for Apps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Apps")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Find {
    want: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    right: Right,
    tool: String,
    #[serde(default)]
    args: serde_json::Map<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Link {
    app: String,
}

enum Do {
    List(String),
    Find(Find),
    Run(Run),
    Link(Link),
    Disconnect(String),
}

fn read<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, Response> {
    serde_json::from_slice(body)
        .map_err(|_| failure(400, "the request body is not what this call takes"))
}

fn plain(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn asked(request: &Incoming) -> Option<Result<Do, Response>> {
    let rest = request.path.strip_prefix("/v1/apps")?;
    let body = &request.body;
    if body.len() > MOST_ARGS {
        return Some(Err(failure(413, "that is too much for an app")));
    }
    let named = |good: bool| {
        good.then_some(())
            .ok_or_else(|| failure(400, "there is no app or tool by such a name"))
    };
    Some(match (request.method.as_str(), rest) {
        ("GET", "") => {
            let search = request.query.strip_prefix("search=").unwrap_or_default();
            // Still written as it was sent, for a query. Anything that would start another value is not.
            if search.len() <= 200 && !search.contains(['&', '#', '=']) {
                Ok(Do::List(search.to_owned()))
            } else {
                Err(failure(400, "that cannot be searched for"))
            }
        }
        ("POST", "/find") => read(body).map(Do::Find),
        ("POST", "/run") => {
            read::<Run>(body).and_then(|r| named(plain(&r.tool)).map(|()| Do::Run(r)))
        }
        ("POST", "/link") => {
            read::<Link>(body).and_then(|l| named(plain(&l.app)).map(|()| Do::Link(l)))
        }
        ("DELETE", _) => {
            let app = rest.strip_prefix('/').unwrap_or_default();
            named(plain(app)).map(|()| Do::Disconnect(app.to_owned()))
        }
        _ => return None,
    })
}

/// Who a person is to Composio: always the same, and nothing to them.
fn user_of(member: &str) -> String {
    use std::fmt::Write as _;
    let digest = Sha256::digest(format!("viv-apps\n{member}"));
    digest.iter().fold("viv-".to_owned(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn cut(text: String, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((at, _)) => text[..at].to_owned(),
        None => text,
    }
}

fn away() -> Response {
    failure(502, "the apps could not be reached")
}

/// What Composio said was wrong, without its own ids.
fn wrong(status: u16, said: &Value) -> Response {
    match status {
        401 | 403 => {
            eprintln!("viv-hub: Composio refused the key ({status})");
            failure(503, "this service's access to apps does not work now")
        }
        429 => failure(429, "too much was asked of the apps at once"),
        500.. => away(),
        _ => {
            let why = said["error"]["message"]
                .as_str()
                .unwrap_or("the app refused it");
            failure(400, &cut(why.to_owned(), 500))
        }
    }
}

impl Apps {
    /// `address` is for a stand-in on this machine.
    ///
    /// # Errors
    /// The key is not one that can be sent.
    pub fn new(address: Option<&str>, key: &str) -> Result<Self, String> {
        Ok(Self {
            composio: Outside::new(address.unwrap_or(ADDRESS), "x-api-key", key)?,
            sessions: Mutex::default(),
        })
    }

    fn sessions(&self) -> std::sync::MutexGuard<'_, HashMap<(String, Right), String>> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn session(&self, user: &str, right: Right) -> Result<String, Response> {
        let name = (user.to_owned(), right);
        if let Some(id) = self.sessions().get(&name) {
            return Ok(id.clone());
        }
        let mut body = json!({
            "user_id": user,
            // Nothing that runs code or raw requests past those rights, and nothing that costs money.
            "workbench": { "enable": false }, "proxy_execute": { "enable": false }, "instant": false,
        });
        match right {
            Right::Look => body["tags"] = json!({ "enable": ["readOnlyHint"] }),
            Right::Act => body["tags"] = json!({ "disable": ["destructiveHint"] }),
            Right::All => {}
        }
        let asked = self.composio.ask(Method::POST, SESSIONS, &[], Some(&body));
        let (status, said) = asked.await.map_err(|_| away())?;
        if status >= 400 {
            return Err(wrong(status, &said));
        }
        let id = said["session_id"].as_str().ok_or_else(away)?.to_owned();
        let mut sessions = self.sessions();
        if sessions.len() >= MOST_SESSIONS {
            sessions.clear();
        }
        sessions.insert(name, id.clone());
        Ok(id)
    }

    /// Asks in the person's session. One that ended is opened again, once.
    async fn ask(
        &self,
        user: &str,
        right: Right,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), Response> {
        for last in [false, true] {
            let id = self.session(user, right).await?;
            let path = format!("{SESSIONS}/{}{path}", part(&id));
            let asked = self.composio.ask(method.clone(), &path, &[], body);
            let (status, said) = asked.await.map_err(|_| away())?;
            if !matches!(status, 404 | 410) || last {
                return Ok((status, said));
            }
            self.sessions().remove(&(user.to_owned(), right));
        }
        Err(away())
    }

    async fn need(
        &self,
        user: &str,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<Value, Response> {
        let (status, said) = self.ask(user, Right::All, method, path, body).await?;
        if status < 400 {
            Ok(said)
        } else {
            Err(wrong(status, &said))
        }
    }

    async fn list(&self, user: &str, search: &str) -> Result<Value, Response> {
        let found = |only: String| async move {
            let path = format!("/toolkits?limit=50{only}");
            self.need(user, Method::GET, &path, None).await
        };
        // One page is not every app there is, so the person's own are asked for by themselves.
        let pages = if search.is_empty() {
            let (own, some) =
                tokio::join!(found("&is_connected=true".to_owned()), found(String::new()));
            vec![own?, some?]
        } else {
            vec![found(format!("&search={search}")).await?]
        };
        let mut seen = std::collections::HashSet::new();
        let mut apps: Vec<Value> = pages
            .iter()
            .filter_map(|page| page["items"].as_array())
            .flatten()
            .filter(|k| k["slug"].as_str().is_some_and(|slug| seen.insert(slug)))
            .map(|k| {
                let own = k["connected_account"].is_object();
                let open = k["is_no_auth"] == true;
                json!({ "slug": k["slug"], "name": k["name"], "connected": own || open, "own": own })
            })
            .collect();
        apps.sort_by_key(|a| a["connected"] != true);
        Ok(json!({ "apps": apps }))
    }

    async fn find(&self, user: &str, want: &str) -> Result<Value, Response> {
        let body = json!({ "queries": [{ "use_case": cut(want.to_owned(), 2_000) }] });
        let said = self
            .need(user, Method::POST, "/search", Some(&body))
            .await?;
        let found = &said["results"][0];
        let slugs = ["primary_tool_slugs", "related_tool_slugs"]
            .into_iter()
            .filter_map(|which| found[which].as_array())
            .flatten()
            .filter_map(Value::as_str)
            .take(6);
        let tools: Vec<Value> = slugs
            .map(|slug| json!({ "slug": slug, "schema": said["tool_schemas"][slug] }))
            .collect();
        let apps: Vec<Value> = said["toolkit_connection_statuses"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|s| json!({ "app": s["toolkit"], "connected": s["has_active_connection"] }))
            .collect();
        let pitfalls: Vec<&Value> = found["known_pitfalls"]
            .as_array()
            .into_iter()
            .flatten()
            .take(4)
            .collect();
        let text = json!({ "tools": tools, "apps": apps, "pitfalls": pitfalls }).to_string();
        Ok(json!({ "text": cut(text, MOST_FOUND) }))
    }

    async fn run(&self, user: &str, run: &Run) -> Result<Value, Response> {
        let body = json!({ "tool_slug": run.tool, "arguments": run.args });
        let asked = self.ask(user, run.right, Method::POST, "/execute", Some(&body));
        let (status, said) = asked.await?;
        if matches!(status, 401 | 403 | 429 | 500..) && said["error"]["code"] != NOT_ALLOWED {
            return Err(wrong(status, &said));
        }
        let words = |v: &Value| v.as_str().map(str::to_owned);
        if status >= 400 {
            let why = words(&said["error"]["message"]);
            return Ok(json!({
                "ok": false, "refused": said["error"]["code"] == NOT_ALLOWED,
                "text": cut(why.unwrap_or_else(|| "The app did not do it.".to_owned()), 1_000),
            }));
        }
        if said["result_type"] == "completed" && (said["error"].is_null() || said["error"] == "") {
            let data = &said["data"];
            let text = slim(data, MOST_TEXT).unwrap_or_else(|| cut(data.to_string(), MOST_TEXT));
            return Ok(json!({ "ok": true, "text": text }));
        }
        let why = words(&said["error"]).or_else(|| words(&said["message"]));
        let text = cut(
            why.unwrap_or_else(|| "The app did not do it.".to_owned()),
            1_000,
        );
        Ok(json!({ "ok": false, "refused": false, "text": text }))
    }

    async fn link(&self, user: &str, app: &str) -> Result<Value, Response> {
        let body = json!({ "toolkit": app });
        let said = self.need(user, Method::POST, "/link", Some(&body)).await?;
        match said["redirect_url"].as_str() {
            Some(url) if url.starts_with("https://") => Ok(json!({ "url": url })),
            _ => Err(away()),
        }
    }

    /// Lets go of the person's connections to `app`, and of nobody else's.
    async fn disconnect(&self, user: &str, app: &str) -> Result<Value, Response> {
        let path = format!(
            "{ACCOUNTS}?user_ids={}&toolkit_slugs={}&limit=20",
            part(user),
            part(app)
        );
        let asked = self.composio.ask(Method::GET, &path, &[], None);
        let (status, said) = asked.await.map_err(|_| away())?;
        if status >= 400 {
            return Err(wrong(status, &said));
        }
        let theirs = said["items"].as_array().into_iter().flatten().filter(|a| {
            // Asked for above, and checked: what is taken away here does not come back.
            a["user_id"] == user && a["toolkit"]["slug"] == app
        });
        for account in theirs {
            let Some(id) = account["id"].as_str() else {
                continue;
            };
            let path = format!("{ACCOUNTS}/{}", part(id));
            let asked = self.composio.ask(Method::DELETE, &path, &[], None);
            let (status, said) = asked.await.map_err(|_| away())?;
            if status >= 400 && status != 404 {
                return Err(wrong(status, &said));
            }
        }
        Ok(json!({}))
    }
}

pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    let wanted = asked(request)?;
    let done = async {
        let apps = sign_ins.apps();
        let on = apps.is_some();
        let member = blocking(db, now, request, move |projects, call| {
            if on {
                take(projects.store, &call.user, call.now, "apps", 1, A_DAY)?;
            }
            Ok(call.user.0.clone())
        })
        .await?;
        let apps = apps.ok_or_else(|| failure(503, "this service has no apps yet"))?;
        let user = user_of(&member);
        match wanted? {
            Do::List(search) => apps.list(&user, &search).await,
            Do::Find(find) => apps.find(&user, &find.want).await,
            Do::Run(run) => apps.run(&user, &run).await,
            Do::Link(link) => apps.link(&user, &link.app).await,
            Do::Disconnect(app) => apps.disconnect(&user, &app).await,
        }
    };
    Some(match done.await {
        Ok(body) => Response { status: 200, body },
        Err(refusal) => refusal,
    })
}
