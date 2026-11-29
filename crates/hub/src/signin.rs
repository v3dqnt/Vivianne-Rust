//! Signing in through an `OpenID` Connect provider (Clerk). The app brings back a code; the hub itself exchanges it,
//! with its own client id, so the code can only have been issued to Vivianne's client, then asks who it is and
//! issues the same kind of token the operator would. Nothing from the provider is kept.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::Url;
use serde_json::{Value, json};
use tokio::sync::Semaphore;
use vivianne_projects::wire::{SignIn, SignInSettings, SignedIn};

use crate::api::Response;
use crate::sessions::valid_user;
use crate::sqlite::Database;

const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REPLY: usize = 64 * 1024;
/// Sign-ins asking the provider at once: the route needs no token, so it is bounded.
const AT_ONCE: usize = 8;
const LIFETIME_MS: u64 = 30 * 24 * 60 * 60 * 1000;
/// Who the person is and their name; no email, and no lasting access.
pub const SCOPE: &str = "openid profile";

/// Who the provider says signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub subject: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum Failed {
    /// The code was refused, or the provider named nobody usable.
    #[error("the sign-in was not accepted")]
    Refused,
    #[error("the sign-in provider can't be reached")]
    Unavailable,
}

#[async_trait]
pub trait IdentityProvider: Send + Sync {
    async fn settings(&self) -> Result<SignInSettings, Failed>;
    async fn identify(&self, sign_in: &SignIn) -> Result<Identity, Failed>;
}

/// The provider at `issuer`, with its endpoints read from its discovery document.
#[derive(Debug)]
pub struct Oidc {
    issuer: Url,
    client_id: String,
    client: reqwest::Client,
}

struct Endpoints {
    authorize: Url,
    token: Url,
    userinfo: Url,
}

impl Oidc {
    /// # Errors
    /// The issuer is not an `https` address, or the client id is missing or is a secret key.
    pub fn new(issuer: &str, client_id: &str) -> Result<Self, String> {
        let issuer = Url::parse(issuer.trim_end_matches('/'))
            .ok()
            .filter(|u| u.scheme() == "https" && u.host_str().is_some() && u.username().is_empty())
            .ok_or(
                "the sign-in issuer is an https address, like https://name.clerk.accounts.dev",
            )?;
        let client_id = client_id.trim();
        if client_id.starts_with("sk_") {
            return Err(
                "that is a secret key, not a client id; it is never needed here".to_owned(),
            );
        }
        if client_id.is_empty() {
            return Err("the sign-in client id is empty".to_owned());
        }
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            issuer,
            client_id: client_id.to_owned(),
            client,
        })
    }

    /// Sends and reads a JSON reply of limited size. A failure is said on stderr without codes or tokens.
    async fn json(&self, request: reqwest::RequestBuilder) -> Result<Value, Failed> {
        let unavailable = |e: reqwest::Error| {
            eprintln!("viv-hub: sign-in provider: {}", e.without_url());
            Failed::Unavailable
        };
        let mut reply = request.send().await.map_err(unavailable)?;
        let status = reply.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(unavailable)? {
            if bytes.len() + chunk.len() > MAX_REPLY {
                return Err(Failed::Unavailable);
            }
            bytes.extend_from_slice(&chunk);
        }
        if !status.is_success() {
            eprintln!("viv-hub: sign-in provider answered {status}");
            return Err(if status.is_client_error() {
                Failed::Refused
            } else {
                Failed::Unavailable
            });
        }
        serde_json::from_slice(&bytes).map_err(|_| Failed::Unavailable)
    }

    async fn endpoints(&self) -> Result<Endpoints, Failed> {
        let at = format!(
            "{}/.well-known/openid-configuration",
            self.issuer.as_str().trim_end_matches('/')
        );
        let found = self.json(self.client.get(at)).await?;
        let endpoint = |name: &str| {
            found[name]
                .as_str()
                .and_then(|text| Url::parse(text).ok())
                // Only where the operator pointed: a document cannot send codes or tokens elsewhere.
                .filter(|u| u.origin() == self.issuer.origin())
                .ok_or_else(|| {
                    eprintln!("viv-hub: the provider's discovery document has no usable {name}");
                    Failed::Unavailable
                })
        };
        Ok(Endpoints {
            authorize: endpoint("authorization_endpoint")?,
            token: endpoint("token_endpoint")?,
            userinfo: endpoint("userinfo_endpoint")?,
        })
    }
}

/// `pairs` as a form body.
fn form(pairs: &[(&str, &str)]) -> String {
    let mut url = Url::parse("http://form.invalid").ok();
    if let Some(url) = url.as_mut() {
        url.query_pairs_mut().extend_pairs(pairs);
    }
    url.and_then(|u| u.query().map(str::to_owned))
        .unwrap_or_default()
}

#[async_trait]
impl IdentityProvider for Oidc {
    async fn settings(&self) -> Result<SignInSettings, Failed> {
        let endpoints = self.endpoints().await?;
        Ok(SignInSettings {
            authorize_endpoint: endpoints.authorize.to_string(),
            client_id: self.client_id.clone(),
            scope: SCOPE.to_owned(),
        })
    }

    async fn identify(&self, sign_in: &SignIn) -> Result<Identity, Failed> {
        let endpoints = self.endpoints().await?;
        let body = form(&[
            ("grant_type", "authorization_code"),
            ("client_id", &self.client_id),
            ("code", &sign_in.code),
            ("redirect_uri", &sign_in.redirect_uri),
            ("code_verifier", &sign_in.code_verifier),
        ]);
        let tokens = self
            .json(
                self.client
                    .post(endpoints.token)
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(body),
            )
            .await?;
        let token = tokens["access_token"].as_str().ok_or(Failed::Refused)?;
        let who = self
            .json(self.client.get(endpoints.userinfo).bearer_auth(token))
            .await?;
        let name = ["name", "preferred_username", "username"]
            .iter()
            .find_map(|key| who[*key].as_str().filter(|n| !n.trim().is_empty()))
            .map(str::to_owned);
        Ok(Identity {
            subject: who["sub"].as_str().ok_or(Failed::Refused)?.to_owned(),
            name,
        })
    }
}

/// Only a callback on the person's own machine, as the app listens for it.
fn loopback_callback(uri: &str) -> bool {
    uri.strip_prefix("http://127.0.0.1:")
        .and_then(|rest| rest.strip_suffix("/callback"))
        .is_some_and(|port| port.parse::<u16>().is_ok_and(|p| p > 0))
}

fn well_formed(sign_in: &SignIn) -> bool {
    let verifier = &sign_in.code_verifier;
    (1..=2048).contains(&sign_in.code.len())
        && (43..=128).contains(&verifier.len())
        && verifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~".contains(c))
        && loopback_callback(&sign_in.redirect_uri)
}

fn said(status: u16, text: &str) -> Response {
    Response {
        status,
        body: json!({ "error": text }),
    }
}

fn answer(value: &impl serde::Serialize) -> Response {
    Response {
        status: 200,
        body: serde_json::to_value(value).unwrap_or(Value::Null),
    }
}

fn refused(failed: &Failed) -> Response {
    match failed {
        Failed::Refused => said(401, &failed.to_string()),
        Failed::Unavailable => said(503, &failed.to_string()),
    }
}

/// The `/v1/sign-in` route.
pub struct SignIns {
    provider: Option<Box<dyn IdentityProvider>>,
    slots: Semaphore,
}

impl std::fmt::Debug for SignIns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignIns")
            .field("configured", &self.provider.is_some())
            .finish_non_exhaustive()
    }
}

impl SignIns {
    #[must_use]
    pub fn new(provider: Option<Box<dyn IdentityProvider>>) -> Self {
        Self {
            provider,
            slots: Semaphore::new(AT_ONCE),
        }
    }

    pub async fn handle(&self, db: &Database, now: u64, method: &str, body: &[u8]) -> Response {
        let Some(provider) = &self.provider else {
            return said(
                404,
                "this service has no sign-in set up; ask its operator for a token",
            );
        };
        let Ok(_slot) = self.slots.try_acquire() else {
            return said(429, "too many sign-ins at once; try again");
        };
        match method {
            "GET" => match provider.settings().await {
                Ok(settings) => answer(&settings),
                Err(failed) => refused(&failed),
            },
            "POST" => {
                let Ok(sign_in) = serde_json::from_slice::<SignIn>(body) else {
                    return said(400, "the request body is not what this call takes");
                };
                if !well_formed(&sign_in) {
                    return said(400, "that is not a sign-in from the app");
                }
                let who = match provider.identify(&sign_in).await {
                    Ok(who) => who,
                    Err(failed) => return refused(&failed),
                };
                if !valid_user(&who.subject) {
                    return refused(&Failed::Refused);
                }
                match db.issue_token(&who.subject.as_str().into(), now, LIFETIME_MS) {
                    Ok(token) => answer(&SignedIn {
                        token,
                        user: who.subject,
                        name: who.name,
                    }),
                    Err(_) => said(503, "the sign-in could not be saved"),
                }
            }
            _ => said(404, "there is no such call"),
        }
    }
}

#[cfg(test)]
#[path = "signin_tests.rs"]
mod tests;
