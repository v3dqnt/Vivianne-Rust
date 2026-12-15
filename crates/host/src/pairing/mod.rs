//! Working with a partner: which projects are paired, as the connection asks, invitations, and the Multiplayer page
//! without a screen.

mod page;

use std::path::Path;

use vivianne_multiplayer::invites::Book;
use vivianne_multiplayer::{Paired, Projects};
use vivianne_runtime::projects::{self, Project};

pub use page::{PairPage, Pairing, Said};

/// The paired projects as `~/.viv/agent/projects.json` has them.
#[derive(Debug, Default)]
pub struct PairedProjects;

pub(crate) fn paired(project: Project) -> Option<Paired> {
    let pairing = project.pairing()?;
    Some(Paired {
        id: project.id,
        folder: project.path?.into(),
        peer_id: pairing.peer_id,
        peer_display_name: pairing.peer_display_name,
        git_remote: pairing.git_remote,
    })
}

impl Projects for PairedProjects {
    fn for_peer(&self, peer_id: &str) -> Option<Paired> {
        paired(projects::for_peer(peer_id)?)
    }

    fn for_folder(&self, folder: &Path) -> Option<Paired> {
        paired(projects::paired_at(folder)?)
    }

    fn inviting(&self) -> bool {
        Book::default().any(chrono::Utc::now().timestamp())
    }

    /// A good invitation pairs its folder's project with the machine that showed it.
    fn redeem(&self, token: &str, peer_id: &str) -> bool {
        let Some(folder) = Book::default().redeem(token, chrono::Utc::now().timestamp()) else {
            return false;
        };
        projects::pair(&folder, peer_id, None, None).is_ok()
    }
}
