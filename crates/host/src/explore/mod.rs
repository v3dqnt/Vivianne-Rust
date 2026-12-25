//! Shared projects: finding them, joining them, making your own and running it. The calls are
//! `vivianne_hub_client`'s; the service decides who may do what.
//!
//! "Project" here is a shared project on the service, not the folder the app works in. Its text is written by
//! strangers: an interface draws it as plain text, and it is never put in front of a model. The one place with
//! pictures and links is a project's showcase (`showcase.rs`), where each is checked before it is shown.

mod actions;
mod command;
mod connect;
mod crowd;
mod directory;
mod marketplace;
mod online;
mod page;
mod pc_projects;
mod profile_sync;
mod project;
mod scan;
mod showcase;
mod unpublished;
mod words;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::model::{Project, ProjectId};
use vivianne_projects::wire::{
    Audit, Listing, Members, Mine, Requests, Seen, SignInSettings, Standing,
};

pub use actions::{Action, Draft, Question};
pub use command::Command;
pub use crowd::{Crowd, FriendChange, Joined};
pub use directory::{Directory, Found, PersonPage, TheirProject};
pub use marketplace::{Checked, Queued};
pub use online::Here;
pub use page::{
    Account, Asked, Button, Card, Chip, FormStart, Front as FrontPage, Page, Policy, Yours,
};
pub use project::{Activity, Member, Membership, People, ProjectPage, Setting, Tab, Text, Waiting};
pub use scan::Scanned;
pub use showcase::{Contributor, Entry, Picture, Showcase, Video};
pub use words::{allowed, host_of, joining, person, role_choices, slug_of, tags_of};

/// What the service returns in one page of the directory.
const PAGE: usize = 50;

pub type Service = Client<Arc<dyn Transport>>;

/// The two lists of the front page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Front {
    #[default]
    Discover,
    Yours,
    /// The projects waiting for a reviewer; only a reviewer has it.
    Review,
}

/// The parts of one project's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Section {
    Overview,
    Changelog,
    Requests,
    People,
    Settings,
    Activity,
}

/// A project opened from a list.
#[derive(Debug, Clone)]
struct Open {
    listing: Listing,
    /// The whole record, which only an active member is given.
    record: Option<Box<Project>>,
    /// Unknown while signed out or loading.
    standing: Option<Standing>,
    /// One key per press of "ask to join", kept until it succeeds so a retry asks once.
    key: Option<String>,
    section: Section,
    requests: Option<Requests>,
    members: Option<Members>,
    audit: Option<Audit>,
    /// Pictures, videos, changelog and contributors; read with the overview and the changelog.
    page: Option<vivianne_projects::page::Page>,
    /// The service answered that it keeps no project pages.
    pages_off: bool,
    /// Changes kept on this computer, not yet published.
    unpublished: Option<unpublished::Unpublished>,
    /// The page shows what can be changed; changes go into the draft.
    editing: bool,
    /// The latest check before listing, for those who may publish.
    review: Option<vivianne_projects::review::Review>,
}

impl Open {
    fn new(listing: Listing) -> Self {
        Self {
            listing,
            record: None,
            standing: None,
            key: None,
            section: Section::Overview,
            requests: None,
            members: None,
            audit: None,
            page: None,
            pages_off: false,
            unpublished: None,
            editing: false,
            review: None,
        }
    }
}

#[derive(Default)]
#[allow(clippy::struct_excessive_bools)]
struct State {
    service: Option<Service>,
    /// Which service this is, so an answer from one left behind is dropped.
    generation: u64,
    address: Option<String>,
    /// The signed-in person's id, and their name where the service has one.
    user: Option<String>,
    name: Option<String>,
    listings: Vec<Listing>,
    more: bool,
    mine: Mine,
    search: String,
    category: String,
    front: Front,
    open: Option<Open>,
    form: Option<actions::Form>,
    /// How to sign in here, when the service offers it.
    sign_in: Option<SignInSettings>,
    waiting: Option<connect::Waiting>,
    /// Your name and bio have been reconciled with the account on this connection.
    profile_synced: bool,
    /// The panel for using another service is showing.
    connecting: bool,
    /// Your friends and requests, as last read; `friends_missing` when the service has none.
    friends: vivianne_projects::wire::Friends,
    friends_missing: bool,
    /// What went wrong on the Multiplayer page, kept apart from the shared-projects page's.
    crowd_problem: Option<String>,
    /// The People search and the person open from it.
    people: directory::Directory,
    /// The shared projects' presence channels, and whether the service says where they are.
    rooms: online::Rooms,
    online_missing: bool,
    /// Where the presence channels are, once the service has said.
    channel: Option<(String, String)>,
    /// The projects waiting for a reviewer; `None` for anyone who is not one.
    queue: Option<Vec<vivianne_hub_client::HeldProject>>,
    /// Where drafts are kept; `~/.viv/hub/unpublished` unless a test says otherwise.
    drafts: Option<std::path::PathBuf>,
    /// The search last answered; behind `asked` while one is running.
    answered: u64,
    asked: u64,
    /// What went wrong, and what just worked.
    problem: Option<String>,
    notice: Option<String>,
}

impl State {
    /// Says what went wrong. A token the service no longer accepts is put down, so the page goes on browsing
    /// instead of failing on every open.
    fn failed(&mut self, error: &Error) {
        self.notice = None;
        let had_token = self.service.as_ref().is_some_and(Service::signed_in);
        if *error == Error::SignedOut && had_token {
            self.service = self.service.as_ref().map(Service::signed_out);
            self.user = None;
            self.name = None;
            self.mine = Mine::default();
            self.leave_rooms();
            self.problem = Some(
                "The service no longer accepts your sign-in. You're browsing; sign in again."
                    .to_owned(),
            );
            return;
        }
        self.problem = Some(error.to_string());
    }

    /// Signed out or on another service: no channel stays joined, and nothing about the old one is kept.
    fn leave_rooms(&mut self) {
        self.rooms.stop();
        self.channel = None;
        self.online_missing = false;
        self.friends = vivianne_projects::wire::Friends::default();
    }

    fn clear_messages(&mut self) {
        self.problem = None;
        self.notice = None;
    }

    /// Where drafts are kept, and which service they belong to.
    fn drafts_dir(&self) -> (std::path::PathBuf, String) {
        let dir = self
            .drafts
            .clone()
            .unwrap_or_else(|| vivianne_ai::paths::viv_home_path(&["hub", "unpublished"]));
        (dir, self.address.clone().unwrap_or_default())
    }

    /// The open project, if it is still the one asked about on the same service.
    fn open_at(&mut self, generation: u64, id: &ProjectId) -> Option<&mut Open> {
        if self.generation != generation {
            return None;
        }
        self.open.as_mut().filter(|o| o.listing.id == *id)
    }
}

/// The shared projects page, without a screen. Each call does its work and the caller then reads [`Explore::page`].
#[derive(Default)]
pub struct Explore {
    state: Mutex<State>,
}

impl std::fmt::Debug for Explore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The service holds a token.
        f.debug_struct("Explore").finish_non_exhaustive()
    }
}

impl Explore {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A page over a service already made, such as a stand-in.
    #[must_use]
    pub fn with_service(service: Service) -> Self {
        let explore = Self::new();
        explore.state().service = Some(service);
        explore
    }

    /// Keeps drafts in `dir` instead of `~/.viv`.
    #[must_use]
    pub fn with_drafts_in(self, dir: std::path::PathBuf) -> Self {
        self.state().drafts = Some(dir);
        self
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn service(&self) -> Option<(Service, u64)> {
        let state = self.state();
        state.service.clone().map(|s| (s, state.generation))
    }

    #[must_use]
    pub fn page(&self) -> Page {
        page::of(&self.state())
    }

    /// The projects you belong to, as listed.
    #[must_use]
    pub fn memberships(&self) -> Vec<Listing> {
        self.state()
            .mine
            .projects
            .iter()
            .map(|entry| entry.project.clone())
            .collect()
    }

    /// Reads the front page again and, when signed in, what is mine.
    pub async fn refresh(&self) {
        let open = {
            let mut state = self.state();
            if state.service.is_none() {
                return;
            }
            state.clear_messages();
            state.open.as_ref().map(|o| o.listing.id.clone())
        };
        futures::join!(
            self.load_page(None),
            self.load_mine(),
            self.load_sign_in(),
            self.load_queue(),
            async {
                if let Some(id) = open {
                    self.load_project(id).await;
                }
            }
        );
    }

    /// Searches the directory, which is also how a category is chosen.
    pub async fn search(&self, text: &str, category: &str) {
        {
            let mut state = self.state();
            text.clone_into(&mut state.search);
            category.clone_into(&mut state.category);
            state.open = None;
            state.front = Front::Discover;
        }
        self.load_page(None).await;
    }

    /// The next page of the directory.
    pub async fn more(&self) {
        let after = {
            let state = self.state();
            state
                .listings
                .last()
                .filter(|_| state.more)
                .map(|l| l.slug.clone())
        };
        if let Some(after) = after {
            self.load_page(Some(after)).await;
        }
    }

    pub fn set_front(&self, front: Front) {
        self.state().front = front;
    }

    pub fn toggle_connecting(&self) {
        let mut state = self.state();
        state.connecting = !state.connecting;
    }

    /// Opens a project's page: one from a list, or one you belong to or asked to join.
    pub async fn show(&self, id: &str) {
        let found = {
            let state = self.state();
            let mine = state.mine.projects.iter().map(|e| &e.project);
            let asked = state
                .mine
                .requests
                .iter()
                .filter_map(|r| r.project.as_ref());
            let open = state.open.as_ref().map(|o| &o.listing);
            state
                .listings
                .iter()
                .chain(mine)
                .chain(asked)
                .chain(open)
                .find(|l| l.id.0 == id)
                .cloned()
        };
        if let Some(listing) = found {
            self.show_listing(listing).await;
        }
    }

    async fn show_listing(&self, listing: Listing) {
        let id = listing.id.clone();
        {
            let mut state = self.state();
            state.clear_messages();
            state.form = None;
            let mut open = Open::new(listing);
            let (dir, address) = state.drafts_dir();
            open.unpublished = unpublished::load(&dir, &address, &open.listing.id);
            state.open = Some(open);
        }
        self.load_project(id).await;
    }

    pub fn back(&self) {
        let mut state = self.state();
        state.open = None;
        state.form = None;
        state.clear_messages();
    }

    async fn load_page(&self, after: Option<String>) {
        let Some((service, generation)) = self.service() else {
            return;
        };
        let (asked, text, category) = {
            let mut state = self.state();
            state.asked += 1;
            (state.asked, state.search.clone(), state.category.clone())
        };
        let found = service.directory(&text, &category, after.as_deref()).await;
        let mut state = self.state();
        if state.asked != asked || state.generation != generation {
            return;
        }
        state.answered = asked;
        match found {
            Ok(found) => {
                state.more = found.projects.len() >= PAGE;
                if after.is_none() {
                    state.listings = found.projects;
                } else {
                    state.listings.extend(found.projects);
                }
            }
            // The directory is always there on a real service.
            Err(Error::NotFound) => {
                state.problem =
                    Some("No shared-projects service answers at this address yet.".to_owned());
            }
            Err(error) => state.failed(&error),
        }
    }

    #[allow(clippy::await_holding_lock)] // the guard is dropped before the later await
    async fn load_mine(&self) {
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            let mut state = self.state();
            state.mine = Mine::default();
            state.user = None;
            state.name = None;
            return;
        };
        let found = async {
            let me = service.me().await?;
            Ok::<_, Error>((me, service.mine().await?))
        }
        .await;
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        let to_sync = match found {
            Ok((me, mine)) => {
                state.user = Some(me.user.clone());
                // An interface is never given an address (R4.8).
                state.name = me.name.clone().filter(|name| !name.contains('@'));
                state.mine = mine;
                // Once per connection: later reads must not overwrite a change made here and not yet sent.
                (!std::mem::replace(&mut state.profile_synced, true)).then_some(me)
            }
            Err(error) => {
                state.failed(&error);
                None
            }
        };
        drop(state);
        if let Some(me) = to_sync {
            self.sync_profile_down(&service, me).await;
        }
    }

    /// Reads the open project and where you stand with it.
    async fn load_project(&self, id: ProjectId) {
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            return;
        };
        let found: Result<(Standing, Seen), Error> = async {
            let standing = service.standing(&id).await?;
            Ok((standing, service.project(&id).await?))
        }
        .await;
        let section = {
            let mut state = self.state();
            // The person may have gone back or opened another.
            if state.open_at(generation, &id).is_none() {
                return;
            }
            match found {
                Ok((standing, seen)) => {
                    let Some(open) = state.open_at(generation, &id) else {
                        return;
                    };
                    open.standing = Some(standing);
                    open.listing = seen.listing();
                    open.record = match seen {
                        Seen::Record(record) => Some(record),
                        Seen::Listing(_) => None,
                    };
                    open.section
                }
                Err(error) => {
                    state.failed(&error);
                    return;
                }
            }
        };
        self.load_review(&id).await;
        self.load_section(section).await;
    }

    pub async fn pick_section(&self, section: Section) {
        {
            let mut state = self.state();
            if let Some(open) = state.open.as_mut() {
                open.section = section;
            }
            state.clear_messages();
        }
        self.load_section(section).await;
    }

    /// Reads what a tab shows.
    async fn load_section(&self, section: Section) {
        let Some((service, generation)) = self.service() else {
            return;
        };
        let Some(id) = self.state().open.as_ref().map(|o| o.listing.id.clone()) else {
            return;
        };
        match section {
            Section::Requests => {
                let found = service.waiting(&id).await;
                let mut state = self.state();
                match found {
                    Ok(found) => {
                        if let Some(open) = state.open_at(generation, &id) {
                            open.requests = Some(found);
                        }
                    }
                    Err(error) => state.failed(&error),
                }
            }
            Section::People => {
                let found = service.members(&id).await;
                let mut state = self.state();
                match found {
                    Ok(found) => {
                        if let Some(open) = state.open_at(generation, &id) {
                            open.members = Some(found);
                        }
                    }
                    Err(error) => state.failed(&error),
                }
            }
            // The activity names people, so the members are read with it.
            Section::Activity => {
                let found = async {
                    let audit = service.audit(&id).await?;
                    Ok::<_, Error>((audit, service.members(&id).await?))
                }
                .await;
                let mut state = self.state();
                match found {
                    Ok((audit, members)) => {
                        if let Some(open) = state.open_at(generation, &id) {
                            open.audit = Some(audit);
                            open.members = Some(members);
                        }
                    }
                    Err(error) => state.failed(&error),
                }
            }
            Section::Overview | Section::Changelog => self.load_showcase().await,
            Section::Settings => {}
        }
    }

    /// After a change: the page, the lists and what is mine are read again.
    async fn changed(&self) {
        let open = self.state().open.as_ref().map(|o| o.listing.id.clone());
        if let Some(id) = open {
            self.load_project(id).await;
        }
        self.load_page(None).await;
        self.load_mine().await;
    }
}
