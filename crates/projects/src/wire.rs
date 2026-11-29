//! The bodies of the hub's calls, said once for the server and its clients (R1.6). A caller never sends who it is.

use serde::{Deserialize, Serialize};

use crate::about::About;
use crate::membership::Status;
use crate::model::{JoinPolicy, Lifecycle, Visibility};
use crate::permission::Role;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Create {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub visibility: Visibility,
    #[serde(default)]
    pub join_policy: JoinPolicy,
    #[serde(default, flatten)]
    pub about: About,
}

/// The listing as it should now read. `revision` is the project's as the caller read it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditListing {
    pub revision: u64,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default, flatten)]
    pub about: About,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetVisibility {
    pub visibility: Visibility,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetLifecycle {
    pub lifecycle: Lifecycle,
}

/// `user` here is the person being invited or offered, never the caller.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invite {
    pub user: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetRole {
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetStatus {
    pub status: Status,
    #[serde(default)]
    pub block: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Join {
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decide {
    pub revision: u64,
    /// The role to approve with; absent or null rejects.
    #[serde(default)]
    pub approve_as: Option<Role>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub user: String,
    #[serde(default)]
    pub confirmed: bool,
}
