//! The Multiplayer page's people: the projects you own or joined (from `/v1/mine`), and your friends with the requests
//! either way (`/v1/friends`). Who is online in those projects comes later, from each project's presence channel.

use serde::Serialize;
use vivianne_hub_client::Error;
use vivianne_projects::membership::Status;
use vivianne_projects::permission::Role;
use vivianne_projects::wire::Friends;

use super::Explore;

/// One project you belong to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub role: Role,
    pub owner: bool,
    /// Who else is here now, by name; empty while nobody is or before the room is heard.
    pub online: Vec<super::Here>,
}

/// What the Multiplayer page shows about people.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Crowd {
    pub signed_in: bool,
    /// Your handle; without one you cannot ask anyone to be friends.
    pub handle: Option<String>,
    /// Owned first, then the ones you joined; only active memberships.
    pub projects: Vec<Joined>,
    pub friends: Friends,
    /// The service has no friends yet (an older service): the list is not offered, rather than failing.
    pub friends_missing: bool,
    /// The service does not say where the presence channels are: who is online cannot be shown.
    pub online_missing: bool,
    pub problem: Option<String>,
}

/// A change to the friends list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FriendChange {
    Ask,
    Accept,
    Drop,
}

impl Explore {
    /// The people side of the page, as last read.
    #[must_use]
    pub fn crowd(&self) -> Crowd {
        let state = self.state();
        let mut projects: Vec<Joined> = state
            .mine
            .projects
            .iter()
            .filter(|entry| entry.status == Status::Active)
            .map(|entry| Joined {
                id: entry.project.id.0.clone(),
                name: entry.project.name.clone(),
                summary: entry.project.summary.clone(),
                role: entry.role,
                owner: entry.role == Role::Owner,
                online: state.rooms.here(
                    &entry.project.id.0,
                    state.user.as_deref().unwrap_or_default(),
                ),
            })
            .collect();
        projects.sort_by(|a, b| {
            b.owner
                .cmp(&a.owner)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Crowd {
            signed_in: state.user.is_some(),
            handle: state.friends.handle.clone(),
            projects,
            friends: state.friends.clone(),
            friends_missing: state.friends_missing,
            online_missing: state.online_missing,
            problem: state.crowd_problem.clone(),
        }
    }

    /// Reads your projects and friends again.
    pub async fn load_crowd(&self) {
        self.load_mine().await;
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            let mut state = self.state();
            state.friends = Friends::default();
            state.rooms.stop();
            return;
        };
        let found = service.friends().await;
        self.keep_friends(generation, found);
        self.watch_rooms(&service, generation).await;
    }

    /// Watches the presence of your shared projects, owned first, at most [`super::online::MOST_ROOMS`].
    async fn watch_rooms(&self, service: &super::Service, generation: u64) {
        let known = self.state().channel.clone();
        let channel = match known {
            Some(channel) => Some(channel),
            None => match service.realtime_token().await {
                Ok(token) => token.url.zip(token.key),
                Err(Error::NotFound) => None,
                // A passing failure changes nothing: joined rooms stay, and the next read asks again.
                Err(_) => return,
            },
        };
        let (rooms, me, name, wanted) = {
            let mut state = self.state();
            if state.generation != generation {
                return;
            }
            state.online_missing = channel.is_none();
            state.channel.clone_from(&channel);
            let mut entries: Vec<_> = state
                .mine
                .projects
                .iter()
                .filter(|e| e.status == Status::Active)
                .collect();
            entries.sort_by_key(|e| e.role != Role::Owner);
            let wanted: Vec<super::online::Want> = entries
                .into_iter()
                .take(super::online::MOST_ROOMS)
                .map(|e| super::online::Want {
                    id: e.project.id.0.clone(),
                    role: e.role,
                })
                .collect();
            (
                state.rooms.clone(),
                state.user.clone().unwrap_or_default(),
                state.name.clone().unwrap_or_default(),
                wanted,
            )
        };
        match channel {
            Some((url, key)) => rooms.watch(service, &url, &key, &me, &name, wanted).await,
            None => rooms.stop(),
        }
    }

    /// Asks, accepts, or takes away whatever is between you and `handle`.
    pub async fn change_friend(&self, change: FriendChange, handle: &str) {
        let Some((service, generation)) = self.service().filter(|(s, _)| s.signed_in()) else {
            self.state().crowd_problem = Some("Sign in first.".to_owned());
            return;
        };
        let handle = handle.trim().trim_start_matches('@');
        if handle.is_empty() {
            self.state().crowd_problem = Some("Type their handle.".to_owned());
            return;
        }
        let done = match change {
            FriendChange::Ask => service.ask_friend(handle).await,
            FriendChange::Accept => service.accept_friend(handle).await,
            FriendChange::Drop => service.drop_friend(handle).await,
        };
        self.keep_friends(generation, done);
    }

    fn keep_friends(&self, generation: u64, found: Result<Friends, Error>) {
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        state.crowd_problem = None;
        state.friends_missing = false;
        match found {
            Ok(friends) => state.friends = friends,
            Err(Error::NotFound) if state.friends == Friends::default() => {
                state.friends_missing = true;
            }
            Err(Error::NotFound) => {
                state.crowd_problem = Some("No one has that handle.".to_owned());
            }
            Err(Error::Conflict(said)) => state.crowd_problem = Some(said),
            Err(error) => state.crowd_problem = Some(error.to_string()),
        }
    }
}
