//! A person's side of the shared-projects service. The shapes are `vivianne_projects::wire`'s; nothing here decides
//! who may do what, the service does.

pub mod apps;
pub mod avatar;
pub mod config;
mod http;
pub mod jobs;
pub mod memory;
#[cfg(test)]
mod memory_tests;
pub mod picture;
pub mod realtime;
pub mod signin;
pub mod sync;
#[cfg(test)]
mod sync_tests;
pub mod usage;

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use vivianne_projects::join::JoinRequest;
use vivianne_projects::membership::{Membership, Status};
use vivianne_projects::model::{Lifecycle, Project, ProjectId, Visibility};
use vivianne_projects::permission::Role;
use vivianne_projects::review::{Decision, PublishRequest, Review};
use vivianne_projects::wire::{
    Audit, Create, Directory, EditListing, Me, Members, Mine, OwnRequest, PictureRequest,
    PictureTicket, RealtimeToken, Requests, Seen, SetProfile, SignIn, SignInSettings, SignedIn,
    Standing,
};

pub use http::Http;

/// The most projects one profile sync sends (the service keeps no more).
pub const MOST_PROFILE_PROJECTS: usize = 200;

/// One call to the service.
#[derive(Debug, Clone)]
pub struct Request {
    pub method: &'static str,
    /// Already percent-encoded.
    pub path: String,
    pub query: String,
    pub idempotency_key: Option<String>,
    pub body: Option<Value>,
}

impl Request {
    fn get(path: String) -> Self {
        Self {
            method: "GET",
            path,
            query: String::new(),
            idempotency_key: None,
            body: None,
        }
    }

    fn put(path: String, body: Value) -> Self {
        Self {
            method: "PUT",
            ..Self::post(path, body)
        }
    }

    fn delete(path: String) -> Self {
        Self {
            method: "DELETE",
            ..Self::get(path)
        }
    }

    fn post(path: String, body: Value) -> Self {
        Self {
            method: "POST",
            body: Some(body),
            ..Self::get(path)
        }
    }
}

/// What carries a call. `Err` is that nothing answered.
#[async_trait]
pub trait Transport: Send + Sync {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String>;
}

#[async_trait]
impl Transport for std::sync::Arc<dyn Transport> {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        self.as_ref().send(request, bearer).await
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("the service can't be reached: {0}")]
    Unreachable(String),
    #[error("you are not signed in to the service")]
    SignedOut,
    #[error("there is no such project")]
    NotFound,
    #[error("{0}")]
    Denied(String),
    /// Someone else changed it first; read it again.
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Refused(String),
    #[error("the service answered with something this app doesn't understand")]
    BadReply,
}

/// Percent-encodes everything but the characters that need no escaping, so a value can't become another path or
/// parameter.
fn encoded(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            for nibble in [byte >> 4, byte & 0xf] {
                out.extend(char::from_digit(u32::from(nibble), 16).map(|c| c.to_ascii_uppercase()));
            }
        }
    }
    out
}

/// A path segment: a lone `.` or `..` would be read as moving up.
fn segment(value: &str) -> String {
    match value {
        "." => "%2E".to_owned(),
        ".." => "%2E%2E".to_owned(),
        other => encoded(other),
    }
}

#[derive(Debug, Clone)]
pub struct Client<T> {
    transport: T,
    token: Option<String>,
}

impl<T: Transport> Client<T> {
    #[must_use]
    pub fn new(transport: T, token: Option<String>) -> Self {
        Self { transport, token }
    }

    /// The same service without the token: browsing only.
    #[must_use]
    pub fn signed_out(&self) -> Self
    where
        T: Clone,
    {
        Self {
            transport: self.transport.clone(),
            token: None,
        }
    }

    #[must_use]
    pub fn signed_in(&self) -> bool {
        self.token.is_some()
    }

    async fn call<R: DeserializeOwned>(&self, request: Request, signed: bool) -> Result<R, Error> {
        let bearer = if signed {
            Some(self.token.as_deref().ok_or(Error::SignedOut)?)
        } else {
            None
        };
        let (status, body) = self
            .transport
            .send(&request, bearer)
            .await
            .map_err(Error::Unreachable)?;
        let said = || {
            body["error"]
                .as_str()
                .unwrap_or("the service refused")
                .to_owned()
        };
        match status {
            200 => serde_json::from_value(body).map_err(|_| Error::BadReply),
            401 => Err(Error::SignedOut),
            403 => Err(Error::Denied(said())),
            404 => Err(Error::NotFound),
            409 => Err(Error::Conflict(said())),
            500.. => Err(Error::Unreachable(said())),
            _ => Err(Error::Refused(said())),
        }
    }

    /// Public projects; no sign-in needed, and no token is sent. `after` is the last slug already shown.
    pub async fn directory(
        &self,
        text: &str,
        category: &str,
        after: Option<&str>,
    ) -> Result<Directory, Error> {
        let mut request = Request::get("/v1/directory".to_owned());
        let parts = [
            ("q", Some(text)),
            ("category", Some(category)),
            ("after", after),
        ];
        request.query = parts
            .into_iter()
            .filter_map(|(name, value)| {
                value
                    .filter(|v| !v.is_empty())
                    .map(|v| format!("{name}={}", encoded(v)))
            })
            .collect::<Vec<_>>()
            .join("&");
        self.call(request, false).await
    }

    /// How to sign in here; `NotFound` when the service has no sign-in set up.
    pub async fn sign_in_settings(&self) -> Result<SignInSettings, Error> {
        self.call(Request::get("/v1/sign-in".to_owned()), false)
            .await
    }

    /// Hands the hub what the browser brought back.
    pub async fn sign_in(&self, sign_in: &SignIn) -> Result<SignedIn, Error> {
        let body = serde_json::to_value(sign_in).map_err(|_| Error::BadReply)?;
        self.call(Request::post("/v1/sign-in".to_owned(), body), false)
            .await
    }

    /// Ends this token at the service.
    pub async fn sign_out(&self) -> Result<(), Error> {
        let _: Value = self
            .call(Request::post("/v1/sign-out".to_owned(), json!({})), true)
            .await?;
        Ok(())
    }

    /// A short token for the shared-project channel, for whoever this session belongs to. `NotFound` when the service
    /// has no channel set up. Prefer [`realtime::RealtimeTokens`], which keeps one until it is nearly over.
    pub async fn realtime_token(&self) -> Result<RealtimeToken, Error> {
        self.call(
            Request::post("/v1/realtime-token".to_owned(), json!({})),
            true,
        )
        .await
    }

    /// Who the token belongs to.
    pub async fn me(&self) -> Result<Me, Error> {
        self.call(Request::get("/v1/me".to_owned()), true).await
    }

    /// Changes your own page (name, bio). A field left out is left alone. Answers with the page as it now is.
    pub async fn set_profile(&self, change: &SetProfile) -> Result<Me, Error> {
        let body = serde_json::to_value(change).map_err(|_| Error::BadReply)?;
        self.call(Request::put("/v1/me".to_owned(), body), true)
            .await
    }

    /// Adds or updates this computer's projects on your profile; each stays private until you show it there.
    pub async fn sync_profile_projects(&self, projects: &[Value]) -> Result<Value, Error> {
        self.call(
            Request::put(
                "/v1/me/projects".to_owned(),
                json!({ "projects": projects }),
            ),
            true,
        )
        .await
    }

    /// Where to send one picture (`avatar` or `banner`, of the file kind `ext`). `NotFound` when the service keeps no
    /// pictures.
    pub async fn picture_ticket(&self, kind: &str, ext: &str) -> Result<PictureTicket, Error> {
        let body = serde_json::to_value(PictureRequest {
            kind: kind.to_owned(),
            ext: ext.to_owned(),
        })
        .map_err(|_| Error::BadReply)?;
        self.call(Request::post("/v1/me/picture".to_owned(), body), true)
            .await
    }

    /// People whose handle or name contains `query`, as the service answers (`{"people": [...]}`).
    pub async fn find_people(&self, query: &str) -> Result<Value, Error> {
        let path = format!("/v1/people?q={}", encoded(query));
        self.call(Request::get(path), true).await
    }

    /// One person's page by handle: name, bio, picture addresses and their public projects.
    pub async fn person(&self, handle: &str) -> Result<Value, Error> {
        let path = format!("/v1/people/{}", segment(handle));
        self.call(Request::get(path), true).await
    }

    /// Friends, and requests either way.
    pub async fn friends(&self) -> Result<vivianne_projects::wire::Friends, Error> {
        self.call(Request::get("/v1/friends".to_owned()), true)
            .await
    }

    /// Asks `handle` to be friends, or accepts if they asked first. `Conflict` when the caller has no handle yet.
    pub async fn ask_friend(
        &self,
        handle: &str,
    ) -> Result<vivianne_projects::wire::Friends, Error> {
        self.call(
            Request::post("/v1/friends".to_owned(), json!({ "handle": handle })),
            true,
        )
        .await
    }

    pub async fn accept_friend(
        &self,
        handle: &str,
    ) -> Result<vivianne_projects::wire::Friends, Error> {
        let path = format!("/v1/friends/{}/accept", segment(handle));
        self.call(Request::post(path, json!({})), true).await
    }

    /// Declines, withdraws or unfriends: whatever there is between the caller and `handle` goes.
    pub async fn drop_friend(
        &self,
        handle: &str,
    ) -> Result<vivianne_projects::wire::Friends, Error> {
        let path = format!("/v1/friends/{}", segment(handle));
        self.call(Request::delete(path), true).await
    }

    pub async fn mine(&self) -> Result<Mine, Error> {
        self.call(Request::get("/v1/mine".to_owned()), true).await
    }

    pub async fn project(&self, id: &ProjectId) -> Result<Seen, Error> {
        self.call(
            Request::get(format!("/v1/projects/{}", segment(&id.0))),
            true,
        )
        .await
    }

    pub async fn standing(&self, id: &ProjectId) -> Result<Standing, Error> {
        self.call(
            Request::get(format!("/v1/projects/{}/me", segment(&id.0))),
            true,
        )
        .await
    }

    /// Asks to join. Use one `key` per press of the button, so a retry asks once.
    pub async fn join(&self, id: &ProjectId, note: &str, key: &str) -> Result<OwnRequest, Error> {
        let path = format!("/v1/projects/{}/join-requests", segment(&id.0));
        let mut request = Request::post(path, json!({ "note": note }));
        request.idempotency_key = Some(key.to_owned());
        self.call(request, true).await
    }

    pub async fn withdraw(&self, request_id: &str) -> Result<OwnRequest, Error> {
        let path = format!("/v1/join-requests/{}/withdraw", segment(request_id));
        self.call(Request::post(path, json!({})), true).await
    }

    pub async fn accept_invite(&self, id: &ProjectId) -> Result<(), Error> {
        let path = format!("/v1/projects/{}/invitations/accept", segment(&id.0));
        let _: Value = self.call(Request::post(path, json!({})), true).await?;
        Ok(())
    }

    fn at(id: &ProjectId, rest: &str) -> String {
        format!("/v1/projects/{}{rest}", segment(&id.0))
    }

    /// Makes a project, a draft owned by the caller. Use one `key` per press of the button, so a retry makes one.
    pub async fn create(&self, new: &Create, key: &str) -> Result<Project, Error> {
        let body = serde_json::to_value(new).map_err(|_| Error::BadReply)?;
        let mut request = Request::post("/v1/projects".to_owned(), body);
        request.idempotency_key = Some(key.to_owned());
        self.call(request, true).await
    }

    /// `edit.revision` is the project's as it was read: a change made since is a conflict.
    pub async fn edit_listing(&self, id: &ProjectId, edit: &EditListing) -> Result<Project, Error> {
        let body = serde_json::to_value(edit).map_err(|_| Error::BadReply)?;
        self.call(Request::put(Self::at(id, "/listing"), body), true)
            .await
    }

    pub async fn set_visibility(&self, id: &ProjectId, to: Visibility) -> Result<Project, Error> {
        let body = json!({ "visibility": to });
        self.call(Request::put(Self::at(id, "/visibility"), body), true)
            .await
    }

    /// Names the project's repository, or with `None` takes the name away. `revision` as for `edit_listing`.
    pub async fn set_repository(
        &self,
        id: &ProjectId,
        revision: u64,
        repository: Option<&str>,
    ) -> Result<Project, Error> {
        let body = json!({ "revision": revision, "repository": repository });
        self.call(Request::put(Self::at(id, "/repository"), body), true)
            .await
    }

    pub async fn set_lifecycle(&self, id: &ProjectId, to: Lifecycle) -> Result<Project, Error> {
        let body = json!({ "lifecycle": to });
        self.call(Request::put(Self::at(id, "/lifecycle"), body), true)
            .await
    }

    /// The project's page: pictures, videos, changelog, contributors and releases.
    pub async fn page(&self, id: &ProjectId) -> Result<vivianne_projects::page::Page, Error> {
        self.call(Request::get(Self::at(id, "/page")), true).await
    }

    /// Where to send one picture for the page (`icon` or `screenshot`, of the file kind `ext`).
    pub async fn page_ticket(
        &self,
        id: &ProjectId,
        kind: &str,
        ext: &str,
    ) -> Result<PictureTicket, Error> {
        let body = json!({ "kind": kind, "ext": ext });
        self.call(Request::post(Self::at(id, "/page/upload"), body), true)
            .await
    }

    /// Adds an uploaded picture (`file`) or a video link (`url`) to the page.
    pub async fn add_media(
        &self,
        id: &ProjectId,
        add: &vivianne_projects::page::AddMedia,
    ) -> Result<vivianne_projects::page::Media, Error> {
        let body = serde_json::to_value(add).map_err(|_| Error::BadReply)?;
        self.call(Request::post(Self::at(id, "/page/media"), body), true)
            .await
    }

    pub async fn remove_media(&self, id: &ProjectId, media: &str) -> Result<(), Error> {
        let path = Self::at(id, &format!("/page/media/{}", segment(media)));
        let _: Value = self.call(Request::delete(path), true).await?;
        Ok(())
    }

    /// Writes a new changelog entry, or rewrites `change` when it is given.
    pub async fn write_change(
        &self,
        id: &ProjectId,
        change: Option<&str>,
        entry: &vivianne_projects::page::WriteChange,
    ) -> Result<(), Error> {
        let body = serde_json::to_value(entry).map_err(|_| Error::BadReply)?;
        let _: Value = match change {
            Some(change) => {
                let path = Self::at(id, &format!("/page/changes/{}", segment(change)));
                self.call(Request::put(path, body), true).await?
            }
            None => {
                self.call(Request::post(Self::at(id, "/page/changes"), body), true)
                    .await?
            }
        };
        Ok(())
    }

    pub async fn remove_change(&self, id: &ProjectId, change: &str) -> Result<(), Error> {
        let path = Self::at(id, &format!("/page/changes/{}", segment(change)));
        let _: Value = self.call(Request::delete(path), true).await?;
        Ok(())
    }

    /// Asks for the project to be checked and, if nothing needs a reviewer, listed. `asked.sha` is the pushed commit
    /// the app scanned (empty: the service reads the default branch), `asked.findings` what it found there.
    pub async fn publish(
        &self,
        id: &ProjectId,
        asked: &PublishRequest,
    ) -> Result<Published, Error> {
        let body = serde_json::to_value(asked).map_err(|_| Error::BadReply)?;
        self.call(Request::post(Self::at(id, "/publish"), body), true)
            .await
    }

    /// The project's latest check, for those who may publish it.
    pub async fn review(&self, id: &ProjectId) -> Result<Option<Review>, Error> {
        let said: LatestReview = self
            .call(Request::get(Self::at(id, "/review")), true)
            .await?;
        Ok(said.review)
    }

    /// The projects waiting for a reviewer. Refused (`Denied`) for anyone who is not one.
    pub async fn held(&self) -> Result<Vec<HeldProject>, Error> {
        let said: Held = self
            .call(Request::get("/v1/reviews".to_owned()), true)
            .await?;
        Ok(said.held)
    }

    /// A reviewer's answer for a held project.
    pub async fn decide_review(
        &self,
        id: &ProjectId,
        decision: &Decision,
    ) -> Result<Review, Error> {
        let body = serde_json::to_value(decision).map_err(|_| Error::BadReply)?;
        let path = format!("/v1/reviews/{}", segment(&id.0));
        let said: LatestReview = self.call(Request::post(path, body), true).await?;
        said.review.ok_or(Error::BadReply)
    }

    /// The first page of members, by user id.
    pub async fn members(&self, id: &ProjectId) -> Result<Members, Error> {
        self.call(Request::get(Self::at(id, "/members")), true)
            .await
    }

    /// Requests waiting for a decision.
    pub async fn waiting(&self, id: &ProjectId) -> Result<Requests, Error> {
        self.call(Request::get(Self::at(id, "/join-requests")), true)
            .await
    }

    /// Approves with `approve_as`, or rejects with `None`. `revision` is the request's as it was read.
    pub async fn decide(
        &self,
        request_id: &str,
        revision: u64,
        approve_as: Option<Role>,
    ) -> Result<JoinRequest, Error> {
        let path = format!("/v1/join-requests/{}/decide", segment(request_id));
        let body = json!({ "revision": revision, "approve_as": approve_as });
        self.call(Request::post(path, body), true).await
    }

    pub async fn invite(
        &self,
        id: &ProjectId,
        user: &str,
        role: Role,
    ) -> Result<Membership, Error> {
        let body = json!({ "user": user, "role": role });
        self.call(Request::post(Self::at(id, "/invitations"), body), true)
            .await
    }

    pub async fn set_role(
        &self,
        id: &ProjectId,
        user: &str,
        role: Role,
    ) -> Result<Membership, Error> {
        let path = Self::at(id, &format!("/members/{}/role", segment(user)));
        self.call(Request::put(path, json!({ "role": role })), true)
            .await
    }

    /// Suspend, reinstate or remove someone; removing yourself is leaving. `block` keeps them from asking again.
    pub async fn set_status(
        &self,
        id: &ProjectId,
        user: &str,
        status: Status,
        block: bool,
    ) -> Result<Membership, Error> {
        let path = Self::at(id, &format!("/members/{}/status", segment(user)));
        self.call(
            Request::put(path, json!({ "status": status, "block": block })),
            true,
        )
        .await
    }

    /// Offers ownership; the person must accept it. Only call this after the owner has confirmed.
    pub async fn offer_ownership(&self, id: &ProjectId, user: &str) -> Result<(), Error> {
        let body = json!({ "user": user, "confirmed": true });
        let _: Value = self
            .call(Request::post(Self::at(id, "/owner/offer"), body), true)
            .await?;
        Ok(())
    }

    pub async fn accept_ownership(&self, id: &ProjectId) -> Result<(), Error> {
        let _: Value = self
            .call(
                Request::post(Self::at(id, "/owner/accept"), json!({})),
                true,
            )
            .await?;
        Ok(())
    }

    /// The newest events.
    pub async fn audit(&self, id: &ProjectId) -> Result<Audit, Error> {
        self.call(Request::get(Self::at(id, "/audit")), true).await
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// What publishing answered: the check, and the project as it now is.
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Published {
    pub review: Review,
    pub project: Project,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct LatestReview {
    review: Option<Review>,
}

/// A project waiting for a reviewer, with its repository (which a listing leaves out).
#[derive(Debug, Clone, serde::Deserialize)]
pub struct HeldProject {
    pub project: vivianne_projects::wire::Listing,
    #[serde(default)]
    pub repository: Option<String>,
    pub review: Review,
}

#[derive(Debug, Clone, serde::Deserialize)]
struct Held {
    held: Vec<HeldProject>,
}
