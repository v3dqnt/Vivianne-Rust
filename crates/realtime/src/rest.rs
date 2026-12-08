//! The functions the migration exposes (`0003_swarm.sql`), called over `PostgREST`. Every call carries the person's own
//! token, so the service decides what they may do; this file only builds the requests and reads the answers.

use std::time::Duration;

use serde_json::{Value, json};

/// A reply bigger than this is refused, so a hostile or broken server cannot fill memory.
const MAX_REPLY: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// Not signed in, or the token ended: ask for a new one.
    Unauthorized,
    /// The server said no: a role that cannot, a project that is not theirs.
    Refused(String),
    /// No answer, or one that is not usable.
    Unreachable(String),
}

#[derive(Debug, Clone)]
pub struct Rest {
    base: String,
    key: String,
    http: reqwest::Client,
}

impl Rest {
    /// `base` is the project's address (`https://<ref>.supabase.co`), `key` the publishable one.
    ///
    /// # Errors
    /// The address is not `https` (or `http` on this machine), or the HTTP client could not be built.
    pub fn new(base: &str, key: &str) -> Result<Self, String> {
        let base = base.trim_end_matches('/').to_owned();
        let local = base.starts_with("http://127.0.0.1") || base.starts_with("http://localhost");
        if !base.starts_with("https://") && !local {
            return Err("the project address must be https".into());
        }
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            base,
            key: key.to_owned(),
            http,
        })
    }

    /// Calls one function with `args` as its named parameters.
    ///
    /// # Errors
    /// See [`Failure`].
    pub async fn call(&self, token: &str, function: &str, args: Value) -> Result<Value, Failure> {
        if !function.starts_with("swarm_")
            || function.len() <= 6
            || function.ends_with('_')
            || !function.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        {
            return Err(Failure::Refused("not a team function".into()));
        }
        let response = self
            .http
            .post(format!("{}/rest/v1/rpc/{function}", self.base))
            .header("apikey", &self.key)
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", "application/json")
            .body(args.to_string())
            .send()
            .await
            .map_err(|e| Failure::Unreachable(e.without_url().to_string()))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .await
            .map_err(|e| Failure::Unreachable(e.without_url().to_string()))?;
        if bytes.len() > MAX_REPLY {
            return Err(Failure::Unreachable("the reply was too large".into()));
        }
        if status.as_u16() == 401 {
            return Err(Failure::Unauthorized);
        }
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if !status.is_success() {
            let why = body
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("the service said no");
            return Err(Failure::Refused(why.chars().take(200).collect()));
        }
        Ok(body)
    }
}

/// The parameters of each function, in one place so the names match the SQL.
pub mod args {
    use super::{Value, json};

    #[must_use]
    pub fn claim(
        project: &str,
        id: &str,
        agent: &str,
        areas: &[String],
        paths: &[String],
        intent: &str,
        seconds: i64,
    ) -> Value {
        json!({ "p_project": project, "p_id": id, "p_agent": agent, "p_areas": areas, "p_paths": paths, "p_intent": intent, "p_seconds": seconds })
    }

    #[must_use]
    pub fn release(project: &str, id: &str) -> Value {
        json!({ "p_project": project, "p_id": id })
    }

    #[must_use]
    pub fn claims_live(project: &str) -> Value {
        json!({ "p_project": project })
    }

    #[must_use]
    pub fn memory_add(
        project: &str,
        id: &str,
        kind: &str,
        text: &str,
        agent: &str,
        source: &str,
        supersedes: Option<&str>,
    ) -> Value {
        json!({ "p_project": project, "p_id": id, "p_kind": kind, "p_text": text, "p_agent": agent, "p_source": source, "p_supersedes": supersedes })
    }

    #[must_use]
    pub fn memory_read(project: &str, limit: u32) -> Value {
        json!({ "p_project": project, "p_limit": limit })
    }

    #[must_use]
    pub fn memory_retract(project: &str, id: &str, new_id: &str) -> Value {
        json!({ "p_project": project, "p_id": id, "p_new_id": new_id })
    }

    #[must_use]
    pub fn memory_review(project: &str, id: &str, new_id: &str, accept: bool) -> Value {
        json!({ "p_project": project, "p_id": id, "p_new_id": new_id, "p_accept": accept })
    }

    #[must_use]
    pub fn brief_get(project: &str) -> Value {
        json!({ "p_project": project })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A one-shot local server: reads one request, answers `status` and `body`, hands back what it was sent.
    async fn serve(status: &str, body: String) -> (String, tokio::task::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let status = status.to_owned();
        let task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut seen = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = socket.read(&mut chunk).await.unwrap();
                seen.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&seen).to_string();
                if let Some(at) = text.find("\r\n\r\n") {
                    let length = text
                        .to_lowercase()
                        .split("content-length: ")
                        .nth(1)
                        .and_then(|r| r.split("\r\n").next()?.parse::<usize>().ok())
                        .unwrap_or(0);
                    if seen.len() >= at + 4 + length {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let reply = format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&seen).to_string()
        });
        (base, task)
    }

    #[tokio::test]
    async fn a_call_sends_the_persons_token_and_named_arguments() {
        let (base, seen) = serve("200 OK", r#"{"granted":true}"#.into()).await;
        let rest = Rest::new(&base, "pub-key").unwrap();
        let reply = rest
            .call(
                "jwt-1",
                "swarm_claim",
                args::claim("p1", "c1", "a1", &["auth".into()], &[], "login", 600),
            )
            .await;
        assert_eq!(reply, Ok(json!({ "granted": true })));
        let request = seen.await.unwrap().to_lowercase();
        assert!(
            request.starts_with("post /rest/v1/rpc/swarm_claim "),
            "{request}"
        );
        assert!(
            request.contains("authorization: bearer jwt-1") && request.contains("apikey: pub-key")
        );
        assert!(request.contains(r#""p_project":"p1""#) && request.contains(r#""p_seconds":600"#));
    }

    #[tokio::test]
    async fn refusals_and_signed_out_and_garbage_are_told_apart() {
        let (base, _) = serve("401 Unauthorized", "{}".into()).await;
        assert_eq!(
            Rest::new(&base, "k")
                .unwrap()
                .call("t", "swarm_release", args::release("p", "c"))
                .await,
            Err(Failure::Unauthorized)
        );
        let (base, _) = serve("403 Forbidden", r#"{"message":"not a member"}"#.into()).await;
        assert_eq!(
            Rest::new(&base, "k")
                .unwrap()
                .call("t", "swarm_release", args::release("p", "c"))
                .await,
            Err(Failure::Refused("not a member".into()))
        );
        let (base, _) = serve("200 OK", "x".repeat(MAX_REPLY + 1)).await;
        assert!(matches!(
            Rest::new(&base, "k")
                .unwrap()
                .call("t", "swarm_claims_live", args::claims_live("p"))
                .await,
            Err(Failure::Unreachable(_))
        ));
    }

    #[tokio::test]
    async fn only_team_functions_over_a_safe_address_are_allowed() {
        assert!(Rest::new("http://example.com", "k").is_err());
        let rest = Rest::new("https://x.supabase.co/", "k").unwrap();
        for name in [
            "hub_members",
            "swarm_claim/../x",
            "swarm_",
            "SWARM_claim",
            "swarm_claim?x=1",
        ] {
            let got = rest.call("t", name, json!({})).await;
            assert!(matches!(got, Err(Failure::Refused(_))), "{name}: {got:?}");
        }
    }
}
