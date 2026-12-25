//! Signing in through an `OpenID` Connect provider (Clerk). The app brings back a code; the hub itself exchanges it,
//! with its own client id, so the code can only have been issued to Vivianne's client, then asks who it is and
//! issues the same kind of token the operator would. Nothing from the provider is kept.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::Url;
use serde_json::{Value, json};
use tokio::sync::{OnceCell, Semaphore};
use vivianne_projects::model::UserId;
use vivianne_projects::store::Stored;
use vivianne_projects::wire::{PictureRequest, RealtimeToken, SignIn, SignInSettings, SignedIn};

use crate::api::Response;
use crate::apps::Apps;
use crate::backend::Backend;
use crate::cloud::Cloud;
use crate::keys::Vault;
use crate::limits::Limits;
use crate::people::Picture;
use crate::pictures::{Uploads, path_for};
use crate::realtime::Minter;
use crate::search::Search;
use crate::session_jwt::SessionVerifier;
use crate::sessions::valid_user;

const TIMEOUT: Duration = Duration::from_secs(15);
const MAX_REPLY: usize = 64 * 1024;
/// Sign-ins asking the provider at once: the route needs no token, so it is bounded.
const AT_ONCE: usize = 8;
const LIFETIME_MS: u64 = 30 * 24 * 60 * 60 * 1000;
/// A token traded for the website's session: short, because the website asks again whenever it needs one.
const WEBSITE_LIFETIME_MS: u64 = 60 * 60 * 1000;
/// Who the person is and their name; no email, and no lasting access.
pub const SCOPE: &str = "openid profile";

/// Who the provider says signed in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub subject: String,
    pub name: Option<String>,
    /// Their handle (`preferred_username`), when the provider has one.
    pub username: Option<String>,
    /// Their picture's address: `https`, and nothing else is kept.
    pub avatar: Option<String>,
}

/// A picture address the app may show: `https`, no credentials, one plain line.
fn plain_avatar(address: &str) -> Option<String> {
    let url = Url::parse(address.trim()).ok()?;
    let plain = url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && address.len() <= 500
        && !address.chars().any(|c| c.is_control() || c.is_whitespace());
    plain.then(|| url.to_string())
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
    /// Read once: a signed-out page must not make the hub call the provider each time it is opened.
    found: OnceCell<Endpoints>,
}

#[derive(Debug)]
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
            found: OnceCell::new(),
        })
    }

    /// Sends and reads a JSON reply of limited size. A failure is said on stderr without codes or tokens.
    async fn json(&self, step: &str, request: reqwest::RequestBuilder) -> Result<Value, Failed> {
        let unavailable = |e: reqwest::Error| {
            eprintln!("viv-hub: sign-in, {step}: {}", e.without_url());
            Failed::Unavailable
        };
        let mut reply = request.send().await.map_err(unavailable)?;
        let status = reply.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(unavailable)? {
            if bytes.len() + chunk.len() > MAX_REPLY {
                eprintln!("viv-hub: sign-in, {step}: the reply was too large");
                return Err(Failed::Unavailable);
            }
            bytes.extend_from_slice(&chunk);
        }
        if !status.is_success() {
            eprintln!("viv-hub: sign-in, {step}: the provider answered {status}");
            return Err(if status.is_client_error() {
                Failed::Refused
            } else {
                Failed::Unavailable
            });
        }
        serde_json::from_slice(&bytes).map_err(|_| {
            eprintln!("viv-hub: sign-in, {step}: the reply was not JSON");
            Failed::Unavailable
        })
    }

    async fn endpoints(&self) -> Result<&Endpoints, Failed> {
        self.found
            .get_or_try_init(|| async {
                let at = format!(
                    "{}/.well-known/openid-configuration",
                    self.issuer.as_str().trim_end_matches('/')
                );
                let document = self.json("discovery", self.client.get(at)).await?;
                Endpoints::read(&document, &self.issuer).map_err(|missing| {
                    eprintln!("viv-hub: sign-in, discovery: no usable {missing}");
                    Failed::Unavailable
                })
            })
            .await
    }
}

impl Endpoints {
    /// From a discovery document. Each must be where the operator pointed, so a document cannot send codes or tokens
    /// elsewhere. `Err` names the first that is missing or somewhere else.
    fn read(document: &Value, issuer: &Url) -> Result<Self, &'static str> {
        let endpoint = |name: &'static str| {
            document[name]
                .as_str()
                .and_then(|text| Url::parse(text).ok())
                .filter(|u| u.origin() == issuer.origin())
                .ok_or(name)
        };
        Ok(Self {
            authorize: endpoint("authorization_endpoint")?,
            token: endpoint("token_endpoint")?,
            userinfo: endpoint("userinfo_endpoint")?,
        })
    }
}

impl Identity {
    /// From a userinfo reply: `sub`, and the name, handle and picture where there are any. A GitHub account often has
    /// no `name`, so the handle stands in for it.
    fn read(reply: &Value) -> Option<Self> {
        let text = |key: &str| reply[key].as_str().filter(|n| !n.trim().is_empty());
        let username = ["preferred_username", "username"]
            .iter()
            .find_map(|key| text(key))
            .map(str::to_owned);
        let name = text("name").map(str::to_owned).or_else(|| username.clone());
        Some(Self {
            subject: reply["sub"].as_str().filter(|s| !s.is_empty())?.to_owned(),
            name,
            username,
            avatar: text("picture").and_then(plain_avatar),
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
            authorize_endpoint: endpoints.authorize.as_str().to_owned(),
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
                "token",
                self.client
                    .post(endpoints.token.clone())
                    .header("content-type", "application/x-www-form-urlencoded")
                    .body(body),
            )
            .await?;
        let Some(token) = tokens["access_token"].as_str() else {
            eprintln!("viv-hub: sign-in, token: no access token in the reply");
            return Err(Failed::Refused);
        };
        let who = self
            .json(
                "userinfo",
                self.client
                    .get(endpoints.userinfo.clone())
                    .bearer_auth(token),
            )
            .await?;
        Identity::read(&who).ok_or_else(|| {
            eprintln!("viv-hub: sign-in, userinfo: no `sub`");
            Failed::Refused
        })
    }
}

/// Where the phone app is opened again. Another app on the phone could claim this address too, but the code alone is no
/// use to it: the exchange also takes the verifier, which never leaves the app that asked.
const PHONE_CALLBACK: &str = "vivianne://callback";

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
        && (loopback_callback(&sign_in.redirect_uri) || sign_in.redirect_uri == PHONE_CALLBACK)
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

/// The `/v1/sign-in` route, and the one thing a sign-in is traded for besides the hub's own token:
/// `/v1/realtime-token`.
pub struct SignIns {
    provider: Option<Box<dyn IdentityProvider>>,
    realtime: Option<Minter>,
    /// Where the channel is, said with each token: the Supabase address and its publishable key.
    channel: Option<(String, String)>,
    pictures: Option<Uploads>,
    vault: Option<Arc<Vault>>,
    apps: Option<Arc<Apps>>,
    search: Option<Arc<Search>>,
    cloud: Option<Arc<Cloud>>,
    github: Option<crate::github::Github>,
    sessions: Option<SessionVerifier>,
    slots: Semaphore,
    /// The request limits live here because this is the one piece of per-process state every host already holds.
    limits: Limits,
}

impl std::fmt::Debug for SignIns {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignIns")
            .field("configured", &self.provider.is_some())
            .field("realtime", &self.realtime.is_some())
            .field("website", &self.sessions.is_some())
            .finish_non_exhaustive()
    }
}

impl SignIns {
    #[must_use]
    pub fn new(provider: Option<Box<dyn IdentityProvider>>) -> Self {
        Self {
            provider,
            realtime: None,
            channel: None,
            pictures: None,
            vault: None,
            apps: None,
            search: None,
            cloud: None,
            // Public reads only; a host with a token gives it through `with_github`.
            github: crate::github::Github::new(None).ok(),
            sessions: None,
            slots: Semaphore::new(AT_ONCE),
            limits: Limits::new(),
        }
    }

    /// What counts requests per address and per session.
    #[must_use]
    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Turns on `POST /v1/realtime-token`, signed with `minter`.
    #[must_use]
    pub fn with_realtime(mut self, minter: Minter) -> Self {
        self.realtime = Some(minter);
        self
    }

    /// Says with each realtime token where the channel is: `address` is `https://<ref>.supabase.co`, `key` the
    /// publishable one. Both are public.
    #[must_use]
    pub fn with_channel(mut self, address: &str, key: &str) -> Self {
        self.channel = Some((address.trim_end_matches('/').to_owned(), key.to_owned()));
        self
    }

    /// Turns on `POST /v1/me/picture`: an upload address in the file storage for the caller's own photo or banner.
    #[must_use]
    pub fn with_pictures(mut self, uploads: Uploads) -> Self {
        self.pictures = Some(uploads);
        self
    }

    /// Lets people use other apps through the operator's Composio project.
    #[must_use]
    pub fn with_apps(mut self, apps: Apps) -> Self {
        self.apps = Some(Arc::new(apps));
        self
    }

    #[must_use]
    pub(crate) fn apps(&self) -> Option<Arc<Apps>> {
        self.apps.clone()
    }

    /// Lets people search the web with the operator's Tavily key.
    #[must_use]
    pub fn with_search(mut self, search: Search) -> Self {
        self.search = Some(Arc::new(search));
        self
    }

    #[must_use]
    pub(crate) fn search(&self) -> Option<Arc<Search>> {
        self.search.clone()
    }

    /// Rents a machine for a person's jobs while none of their computers is on. It needs a vault: the key for the work
    /// comes from there.
    #[must_use]
    pub fn with_cloud(mut self, cloud: Cloud) -> Self {
        self.cloud = Some(Arc::new(cloud));
        self
    }

    #[must_use]
    pub(crate) fn cloud(&self) -> Option<Arc<Cloud>> {
        self.cloud.clone()
    }

    /// Keeps a person's provider keys for their other devices, sealed with this.
    #[must_use]
    pub fn with_vault(mut self, vault: Vault) -> Self {
        self.vault = Some(Arc::new(vault));
        self
    }

    #[must_use]
    pub(crate) fn vault(&self) -> Option<Arc<Vault>> {
        self.vault.clone()
    }

    /// Reads project pages' contributors and releases from GitHub with the operator's `github` client.
    #[must_use]
    pub fn with_github(mut self, github: crate::github::Github) -> Self {
        self.github = Some(github);
        self
    }

    pub(crate) fn github(&self) -> Option<&crate::github::Github> {
        self.github.as_ref()
    }

    pub(crate) fn uploads(&self) -> Option<&Uploads> {
        self.pictures.as_ref()
    }

    /// Whether `POST /v1/me/picture` is set up, so a host can skip the storage lookup when it is not.
    #[must_use]
    pub fn pictures_on(&self) -> bool {
        self.pictures.is_some()
    }

    /// `POST /v1/me/picture`: an address to send one picture to. `who` is what storage said of the bearer token.
    pub async fn picture_ticket(
        &self,
        now: u64,
        method: &str,
        who: Option<Stored<Option<UserId>>>,
        body: &[u8],
    ) -> Response {
        let Some(uploads) = &self.pictures else {
            return said(404, "this service keeps no pictures");
        };
        if method != "POST" {
            return said(404, "there is no such call");
        }
        let user = match who {
            Some(Ok(Some(user))) => user,
            Some(Err(_)) => return said(503, "the service could not check the sign-in"),
            None | Some(Ok(None)) => return said(401, "sign in first"),
        };
        let Ok(asked) = serde_json::from_slice::<PictureRequest>(body) else {
            return said(400, "say which picture, and its kind of file");
        };
        let which = match asked.kind.as_str() {
            "avatar" => Picture::Avatar,
            "banner" => Picture::Banner,
            _ => return said(400, "a picture is an avatar or a banner"),
        };
        let Some(path) = path_for(&user, which, &asked.ext, now) else {
            return said(400, "a picture is a png, jpg, webp or gif file");
        };
        match uploads.ticket(&path).await {
            Ok(ticket) => answer(&ticket),
            Err(why) => {
                eprintln!("viv-hub: picture upload: {why}");
                said(503, "a place for the picture could not be made")
            }
        }
    }

    /// Turns on `POST /v1/sign-in/session`: the website's Clerk session, checked by `verifier`, for a short token.
    #[must_use]
    pub fn with_sessions(mut self, verifier: SessionVerifier) -> Self {
        self.sessions = Some(verifier);
        self
    }

    /// `POST /v1/sign-in/session`: the bearer is the website's Clerk session token, not one of the hub's.
    pub async fn website_session<B: Backend>(
        &self,
        db: &B,
        now: u64,
        method: &str,
        token: Option<&str>,
    ) -> Response {
        let Some(verifier) = &self.sessions else {
            return said(404, "this service takes no sign-in from the website");
        };
        if method != "POST" {
            return said(404, "there is no such call");
        }
        let Some(token) = token else {
            return said(401, "sign in first");
        };
        let Ok(_slot) = self.slots.try_acquire() else {
            return said(429, "too many sign-ins at once; try again");
        };
        let user = match verifier.verify(token, now).await {
            Ok(user) => user,
            Err(failed) => return refused(&failed),
        };
        match db.issue_token(&user.as_str().into(), now, WEBSITE_LIFETIME_MS) {
            Ok(token) => answer(&SignedIn {
                token,
                user,
                name: None,
                username: None,
                avatar: None,
            }),
            Err(_) => said(503, "the sign-in could not be saved"),
        }
    }

    /// Whether `POST /v1/realtime-token` is set up, so a host can skip the storage lookup when it is not.
    #[must_use]
    pub fn realtime_on(&self) -> bool {
        self.realtime.is_some()
    }

    /// `POST /v1/realtime-token`: a short token for Supabase, for whoever the bearer token belongs to. `who` is what
    /// storage said of the bearer token (`None`: there was none), looked up by the host where storage may block.
    pub fn realtime_token(
        &self,
        now: u64,
        method: &str,
        who: Option<Stored<Option<UserId>>>,
    ) -> Response {
        let Some(minter) = &self.realtime else {
            return said(404, "this service has no shared-project channel set up");
        };
        if method != "POST" {
            return said(404, "there is no such call");
        }
        let user = match who {
            Some(Ok(Some(user))) => user,
            Some(Err(_)) => return said(503, "the service could not check the sign-in"),
            None | Some(Ok(None)) => return said(401, "sign in first"),
        };
        // No slot is taken: signing is local and quick, and a flood of sign-ins must not stop the channel refreshing.
        match minter.mint(&user.0, now) {
            Ok((token, expires_at)) => answer(&RealtimeToken {
                token,
                expires_at,
                url: self.channel.as_ref().map(|c| c.0.clone()),
                key: self.channel.as_ref().map(|c| c.1.clone()),
            }),
            Err(_) => said(503, "a token could not be made"),
        }
    }

    pub async fn handle<B: Backend>(
        &self,
        db: &B,
        now: u64,
        method: &str,
        body: &[u8],
    ) -> Response {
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
                    eprintln!(
                        "viv-hub: sign-in: the provider's id is not one the service can hold"
                    );
                    return refused(&Failed::Refused);
                }
                if let Some(name) = &who.name
                    && db.set_name(&who.subject.as_str().into(), name).is_err()
                {
                    return said(503, "the sign-in could not be saved");
                }
                match db.issue_token(&who.subject.as_str().into(), now, LIFETIME_MS) {
                    Ok(token) => answer(&SignedIn {
                        token,
                        user: who.subject,
                        name: who.name,
                        username: who.username,
                        avatar: who.avatar,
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
