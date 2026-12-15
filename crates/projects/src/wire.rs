//! The bodies of the hub's calls and replies, said once for the server and its clients (R1.6). A caller never sends
//! who it is.

use serde::{Deserialize, Serialize};

use crate::about::About;
use crate::audit;
use crate::join::JoinRequest;
use crate::membership::{Membership, Status};
use crate::model::{JoinPolicy, Lifecycle, Project, ProjectId, Visibility};
use crate::permission::Role;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Create {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub join_policy: JoinPolicy,
    #[serde(default)]
    pub about: About,
}

/// The listing as it should now read. `revision` is the project's as the caller read it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EditListing {
    pub revision: u64,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub about: About,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetVisibility {
    pub visibility: Visibility,
}

/// The repository as typed, or absent or null for none. `revision` is the project's as the caller read it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRepository {
    pub revision: u64,
    #[serde(default)]
    pub repository: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetLifecycle {
    pub lifecycle: Lifecycle,
}

/// `user` here is the person being invited or offered, never the caller.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invite {
    pub user: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetRole {
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetStatus {
    pub status: Status,
    #[serde(default)]
    pub block: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decide {
    pub revision: u64,
    /// The role to approve with; absent or null rejects.
    #[serde(default)]
    pub approve_as: Option<Role>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub user: String,
    #[serde(default)]
    pub confirmed: bool,
}

// Replies.

/// What anyone may know of a listed project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub id: ProjectId,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    pub visibility: Visibility,
    pub lifecycle: Lifecycle,
    pub join_policy: JoinPolicy,
    #[serde(default)]
    pub about: About,
}

impl From<&Project> for Listing {
    fn from(p: &Project) -> Self {
        Self {
            id: p.id.clone(),
            slug: p.slug.clone(),
            name: p.name.clone(),
            summary: p.summary.clone(),
            visibility: p.visibility,
            lifecycle: p.lifecycle,
            join_policy: p.join_policy,
            about: p.about.clone(),
        }
    }
}

/// One project as asked for: an active member gets the record, anyone else the listing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Seen {
    Record(Box<Project>),
    Listing(Listing),
}

impl Seen {
    #[must_use]
    pub fn listing(&self) -> Listing {
        match self {
            Self::Record(project) => Listing::from(project.as_ref()),
            Self::Listing(listing) => listing.clone(),
        }
    }

    /// The revision an edit follows; only a member is told it.
    #[must_use]
    pub fn revision(&self) -> Option<u64> {
        match self {
            Self::Record(project) => Some(project.revision),
            Self::Listing(_) => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Directory {
    pub projects: Vec<Listing>,
}

/// A request of the caller's own, without who decided or how.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OwnRequest {
    pub id: String,
    pub project: ProjectId,
    pub note: String,
    pub revision: u64,
    pub created_at: u64,
    pub expires_at: u64,
}

impl From<&JoinRequest> for OwnRequest {
    fn from(r: &JoinRequest) -> Self {
        Self {
            id: r.id.clone(),
            project: r.project.clone(),
            note: r.note.clone(),
            revision: r.revision,
            created_at: r.created_at,
            expires_at: r.expires_at,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MineEntry {
    pub project: Listing,
    pub role: Role,
    pub status: Status,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requested {
    pub request: OwnRequest,
    /// Absent when the caller may no longer see the project.
    pub project: Option<Listing>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Mine {
    pub projects: Vec<MineEntry>,
    pub requests: Vec<Requested>,
}

/// What the caller is to one project.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Standing {
    pub role: Option<Role>,
    pub status: Option<Status>,
    pub request: Option<OwnRequest>,
    /// The owner has offered the caller ownership; accepting finishes it.
    #[serde(default)]
    pub offered_ownership: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Me {
    pub user: String,
    /// The name they signed in with, when there is one. Not unique: the id is who they are.
    #[serde(default)]
    pub name: Option<String>,
    /// What they wrote about themselves. Plain text; empty when nothing.
    #[serde(default)]
    pub bio: String,
    /// Where their pictures are kept in the service's file storage, when set. Not a web address.
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    /// Whether they have ever saved their own page, as against a name taken from signing in.
    #[serde(default)]
    pub edited: bool,
}

/// One person on a friends list, named by handle (never by sign-in id).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friend {
    pub handle: String,
    #[serde(default)]
    pub name: Option<String>,
    /// Where their picture is kept in the service's file storage, when set. Not a web address.
    #[serde(default)]
    pub avatar: Option<String>,
    /// When they became friends, or when it was asked. Milliseconds since 1970.
    #[serde(default)]
    pub since: u64,
}

/// `GET /v1/friends`, and the answer to every change of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Friends {
    /// The caller's own handle; without one they cannot ask anyone.
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub friends: Vec<Friend>,
    /// Requests waiting on the caller.
    #[serde(default)]
    pub asked_me: Vec<Friend>,
    /// The caller's requests waiting on others.
    #[serde(default)]
    pub i_asked: Vec<Friend>,
}

/// `PUT /v1/me`: what to change about the caller's page. A field left out is left alone.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetProfile {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    /// Where a picture was put in file storage (`<user>/avatar-<number>.<ext>`); empty takes it away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banner: Option<String>,
}

/// `POST /v1/me/picture`: which picture the caller is about to upload, and its kind of file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PictureRequest {
    /// `avatar` or `banner`.
    pub kind: String,
    /// `png`, `jpg`, `webp` or `gif`.
    pub ext: String,
}

/// Where to put one picture: send the file's bytes to `url` with `PUT`, then name `path` in `PUT /v1/me`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureTicket {
    pub path: String,
    pub url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Members {
    pub members: Vec<Membership>,
    /// Names by user id, where known.
    #[serde(default)]
    pub names: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Requests {
    pub requests: Vec<JoinRequest>,
    #[serde(default)]
    pub names: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Audit {
    pub events: Vec<audit::Event>,
}

// Sign-in.

/// Where the app sends the person to sign in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignInSettings {
    pub authorize_endpoint: String,
    pub client_id: String,
    pub scope: String,
}

/// What the browser brought back, for the hub to exchange.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignIn {
    pub code: String,
    pub code_verifier: String,
    pub redirect_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignedIn {
    pub token: String,
    pub user: String,
    pub name: Option<String>,
    /// The handle they signed in with (GitHub's, through Clerk), when there is one.
    #[serde(default)]
    pub username: Option<String>,
    /// An `https` address of their picture, when there is one. Shown, never trusted.
    #[serde(default)]
    pub avatar: Option<String>,
}

/// A short token for the shared-project channel and database (`POST /v1/realtime-token`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RealtimeToken {
    pub token: String,
    /// When it stops working, in seconds since 1970. Ask again before.
    pub expires_at: u64,
    /// The Supabase project the token is for (`https://<ref>.supabase.co`) and its publishable key, both public. An
    /// older service leaves them out, and then nobody's presence can be shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}
