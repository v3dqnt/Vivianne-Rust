//! Who is online in the shared projects you belong to: one Realtime link per project (`project:<id>`, members only by
//! the channel's own rules), at most [`MOST_ROOMS`], owned first. A link announces you, unless your role only lets
//! you look, and keeps the room's presence. People are shown by name from the project's member list, never by id.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use serde::Serialize;
use serde_json::Value;
use tokio::sync::mpsc;
use vivianne_hub_client::Transport;
use vivianne_hub_client::realtime::RealtimeTokens;
use vivianne_projects::model::ProjectId;
use vivianne_projects::permission::Role;
use vivianne_realtime::link::{self, Config, Heard, Tokens};
use vivianne_realtime::session::{Event, Input};
use vivianne_swarm::presence::{Presence, Status};

use super::Service;

/// Rooms watched at once; each is its own socket. Owned projects come first.
pub const MOST_ROOMS: usize = 8;

/// One person in a room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Here {
    pub name: String,
    pub working: bool,
}

/// What a room holds: each presence key's records, by `phx_ref`.
#[derive(Debug, Default, Clone)]
pub struct Room {
    keys: BTreeMap<String, BTreeMap<String, Presence>>,
    names: BTreeMap<String, String>,
}

fn metas(value: &Value) -> impl Iterator<Item = (&String, Vec<(String, Presence)>)> {
    value.as_object().into_iter().flatten().map(|(key, entry)| {
        let records = entry["metas"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|meta| {
                let reference = meta["phx_ref"].as_str()?.to_owned();
                let presence = serde_json::from_value::<Presence>(meta.clone())
                    .ok()?
                    .cleaned();
                Some((reference, presence))
            })
            .collect();
        (key, records)
    })
}

impl Room {
    pub fn heard(&mut self, event: &Event) {
        match event {
            Event::PresenceState(state) => {
                self.keys.clear();
                for (key, records) in metas(state) {
                    self.keys.insert(key.clone(), records.into_iter().collect());
                }
            }
            Event::PresenceDiff { joins, leaves } => {
                for (key, records) in metas(leaves) {
                    if let Some(held) = self.keys.get_mut(key) {
                        for (reference, _) in records {
                            held.remove(&reference);
                        }
                        if held.is_empty() {
                            self.keys.remove(key);
                        }
                    }
                }
                for (key, records) in metas(joins) {
                    self.keys.entry(key.clone()).or_default().extend(records);
                }
            }
            Event::Broadcast { .. } => {}
        }
    }

    /// Everyone here but `me`, one line per person, by name; someone not on the member list is "A member".
    #[must_use]
    pub fn here(&self, me: &str) -> Vec<Here> {
        let mut people: BTreeMap<&str, bool> = BTreeMap::new();
        for presence in self.keys.values().flat_map(BTreeMap::values) {
            if presence.member != me {
                *people.entry(&presence.member).or_default() |= presence.status == Status::Working;
            }
        }
        let mut out: Vec<Here> = people
            .into_iter()
            .map(|(member, working)| Here {
                name: self
                    .names
                    .get(member)
                    .cloned()
                    .unwrap_or_else(|| "A member".to_owned()),
                working,
            })
            .collect();
        out.sort_by(|a, b| b.working.cmp(&a.working).then_with(|| a.name.cmp(&b.name)));
        out
    }
}

/// Forwards the service's token keeper to the channel.
struct Forward(RealtimeTokens<Arc<dyn Transport>>);

#[async_trait]
impl Tokens for Forward {
    async fn token(&self) -> Result<(String, u64), String> {
        self.0.token().await
    }
}

/// Each link's project, and how to stop it.
type Links = Vec<(String, mpsc::Sender<Input>)>;

/// The rooms being watched, shared with their links.
#[derive(Default, Clone)]
pub struct Rooms {
    heard: Arc<Mutex<BTreeMap<String, Room>>>,
    links: Arc<Mutex<Links>>,
    /// Bumped by every stop, so a `watch` still under way joins nothing afterwards.
    epoch: Arc<AtomicU64>,
}

impl std::fmt::Debug for Rooms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Rooms").finish_non_exhaustive()
    }
}

/// One project to watch.
pub struct Want {
    pub id: String,
    pub role: Role,
}

impl Rooms {
    /// Who is here in `project`, as last heard.
    #[must_use]
    pub fn here(&self, project: &str, me: &str) -> Vec<Here> {
        self.heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(project)
            .map(|r| r.here(me))
            .unwrap_or_default()
    }

    /// The projects watched now.
    fn watching(&self) -> BTreeSet<String> {
        self.links
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Stops every link and forgets every room.
    pub fn stop(&self) {
        let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
        self.epoch.fetch_add(1, Ordering::SeqCst);
        for (_, stop) in links.drain(..) {
            let _ = stop.try_send(Input::Stop);
        }
        self.heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    /// Watches exactly `wanted` (already capped and ordered), starting and stopping links as needed. `url` and `key`
    /// are where the channel is, from the service. `me` is your id, put in presence so the others can name you.
    pub async fn watch(
        &self,
        service: &Service,
        url: &str,
        key: &str,
        me: &str,
        name: &str,
        wanted: Vec<Want>,
    ) {
        let ids: BTreeSet<String> = wanted.iter().map(|w| w.id.clone()).collect();
        if ids == self.watching() {
            return;
        }
        self.stop();
        let epoch = self.epoch.load(Ordering::SeqCst);
        let tokens = Arc::new(Forward(RealtimeTokens::new(service.clone())));
        let device = format!("app-{:016x}", rand_key());
        for want in wanted {
            let names = service
                .members(&ProjectId(want.id.clone()))
                .await
                .map(|m| m.names)
                .unwrap_or_default();
            let (commands, inbox) = mpsc::channel(8);
            // A viewer may look but not announce itself (the channel refuses its presence).
            if want.role > Role::Viewer {
                let presence = Presence {
                    agent: "app".to_owned(),
                    member: me.to_owned(),
                    name: name.to_owned(),
                    branch: String::new(),
                    base: String::new(),
                    status: Status::Idle,
                    intent: String::new(),
                    claims: Vec::new(),
                };
                let _ = commands.try_send(Input::Track(
                    serde_json::to_value(presence).unwrap_or_default(),
                ));
            }
            // Held while joining, so a stop either comes first and nothing is joined, or after and ends it.
            {
                let mut links = self.links.lock().unwrap_or_else(PoisonError::into_inner);
                if self.epoch.load(Ordering::SeqCst) != epoch {
                    return;
                }
                let room = Room {
                    names,
                    ..Room::default()
                };
                self.heard
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .insert(want.id.clone(), room);
                links.push((want.id.clone(), commands));
            }
            let config = Config {
                url: link::socket_url(url, key),
                channel: format!("project:{}", want.id),
                presence_key: device.clone(),
            };
            let (heard, mut hearing) = mpsc::channel(32);
            let tokens = tokens.clone();
            tokio::spawn(async move { link::run(config, tokens.as_ref(), inbox, heard).await });
            let rooms = self.heard.clone();
            let id = want.id;
            tokio::spawn(async move {
                while let Some(event) = hearing.recv().await {
                    if let Heard::Event(event) = event
                        && let Some(room) = rooms
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .get_mut(&id)
                    {
                        room.heard(&event);
                    }
                }
            });
        }
    }
}

/// A key for this run of the app, so two of your computers are two entries.
fn rand_key() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    u64::try_from(now & u128::from(u64::MAX)).unwrap_or_default()
        ^ u64::from(std::process::id()).rotate_left(32)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn meta(reference: &str, member: &str, status: &str) -> Value {
        json!({ "phx_ref": reference, "agent": "a", "member": member, "name": "", "branch": "", "base": "",
                "status": status, "intent": "", "claims": [] })
    }

    #[test]
    fn a_room_names_who_is_here_by_the_member_list_working_first_and_not_you() {
        let mut room = Room {
            names: [("u_bob".to_owned(), "Bob".to_owned())].into(),
            ..Room::default()
        };
        room.heard(&Event::PresenceState(json!({
            "k1": { "metas": [meta("1", "u_me", "idle")] },
            "k2": { "metas": [meta("2", "u_bob", "idle")] },
            "k3": { "metas": [meta("3", "u_stranger", "working")] },
        })));
        assert_eq!(
            room.here("u_me"),
            [
                Here {
                    name: "A member".into(),
                    working: true
                },
                Here {
                    name: "Bob".into(),
                    working: false
                }
            ]
        );
        room.heard(&Event::PresenceDiff {
            joins: json!({}),
            leaves: json!({ "k3": { "metas": [meta("3", "u_stranger", "working")] } }),
        });
        assert_eq!(
            room.here("u_me"),
            [Here {
                name: "Bob".into(),
                working: false
            }]
        );
        room.heard(&Event::PresenceDiff {
            joins: json!({ "k4": { "metas": [meta("4", "u_bob", "working")] } }),
            leaves: json!({}),
        });
        assert_eq!(
            room.here("u_me"),
            [Here {
                name: "Bob".into(),
                working: true
            }],
            "one line per person"
        );
    }

    #[test]
    fn records_that_do_not_read_are_skipped() {
        let mut room = Room::default();
        room.heard(&Event::PresenceState(
            json!({ "k": { "metas": [{ "phx_ref": "1", "member": 5 }] }, "j": 3 }),
        ));
        assert!(room.here("me").is_empty());
    }
}
