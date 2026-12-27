//! The Superbot page: its conversations, the work it handed to this computer, and what there is to hand work to.
//! Everything is read from this computer or from what was last read of the account.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use vivianne_runtime::origin::{By, Handed, PullState, Stands};
use vivianne_runtime::store;

use crate::app::{App, current};
use crate::chat::controller::Chat;
use crate::chat::items::Item;
use crate::{account, sync, work};

const HERE: &str = "here";
const MOST_TALKS: usize = 100;
const MOST_WORKS: usize = 60;
const MOST_THREADS: usize = 20;

#[derive(Debug, Serialize)]
pub struct SuperbotPage {
    pub blocked: Option<&'static str>,
    pub problem: Option<String>,
    pub key: Key,
    pub conversations: Vec<Talk>,
    pub works: Vec<Work>,
    pub places: Vec<Place>,
    pub projects: Vec<Project>,
    pub models: Vec<HandModel>,
}

#[derive(Debug, Serialize)]
pub struct Key {
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Talk {
    pub id: String,
    pub title: String,
    pub at: u64,
    pub from: &'static str,
    pub running: bool,
}

#[derive(Debug, Serialize)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub why: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub places: Vec<&'static str>,
    pub threads: Vec<Thread>,
}

#[derive(Debug, Serialize)]
pub struct Thread {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HandModel {
    pub seat: String,
    pub seat_name: String,
    pub id: String,
    pub name: String,
    pub thinking: Vec<String>,
    pub places: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
pub struct Work {
    pub id: String,
    pub title: String,
    pub at: u64,
    pub state: &'static str,
    pub from: &'static str,
    pub place: String,
    pub project: Option<String>,
    pub model: Option<String>,
    pub thinking: Option<String>,
    pub thread: Option<String>,
    pub said: Option<String>,
    pub pull: Option<PullSeen>,
    pub ask: Option<Ask>,
    pub fresh: bool,
}

#[derive(Debug, Serialize)]
pub struct PullSeen {
    pub number: u64,
    pub state: PullState,
}

#[derive(Debug, Serialize)]
pub struct Ask {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub always: String,
}

/// What the person settled about where and how work is done, for one conversation.
#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Hand {
    pub place: Option<String>,
    pub project: Option<String>,
    pub thread: Option<String>,
    pub model: Option<Picked>,
    pub thinking: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Picked {
    pub seat: String,
    pub id: String,
}

static HANDS: Mutex<Option<HashMap<String, Hand>>> = Mutex::new(None);

pub(crate) fn hand_of(thread: &str) -> Hand {
    let hands = HANDS.lock().unwrap_or_else(PoisonError::into_inner);
    let hand = hands.as_ref().and_then(|all| all.get(thread));
    hand.cloned().unwrap_or_default()
}

/// # Errors
/// What was sent is not a hand.
pub fn set_hand(thread: &str, hand: &str) -> Result<(), String> {
    let hand: Hand = serde_json::from_str(hand).map_err(|_| "That is not a choice.".to_owned())?;
    let mut hands = HANDS.lock().unwrap_or_else(PoisonError::into_inner);
    hands
        .get_or_insert_default()
        .insert(thread.to_owned(), hand);
    Ok(())
}

fn key() -> Key {
    let ready = vivianne_providers::env::selection().is_ok();
    Key {
        ready,
        why: (!ready).then(|| {
            if vivianne_providers::auto::any_key() {
                "A key is saved, but no model is listed for it yet. Pick one under Settings, Providers."
            } else {
                "Add a model key under Settings, Providers, or add your Sarvam key on your phone while this computer \
                 is signed in."
            }
            .to_owned()
        }),
    }
}

fn opened(app: Option<&Arc<App>>, id: &str) -> Option<Arc<Chat>> {
    app.and_then(|app| app.thread(id))
}

/// The yes or no a run of this computer's is waiting for.
fn asking(chat: &Chat) -> Option<Ask> {
    chat.items().into_iter().rev().find_map(|item| match item {
        Item::Approval {
            id,
            title,
            answer: None,
        } => Some(Ask {
            detail: Some(detail_of(chat, &id))
                .filter(|whole| !whole.is_empty())
                .or_else(|| crate::work::local::asked(&chat.thread_id()))
                .unwrap_or_default(),
            id,
            title,
            always: String::new(),
        }),
        _ => None,
    })
}

/// All of what a yes would cover: the whole command, else the whole call.
fn detail_of(chat: &Chat, id: &str) -> String {
    let args = chat.items().into_iter().rev().find_map(|item| match item {
        Item::Tool(tool) if tool.id == id => Some(tool.args),
        _ => None,
    });
    args.map_or_else(String::new, |args| {
        args["command"]
            .as_str()
            .map_or_else(|| args.to_string(), str::to_owned)
    })
}

/// How handed-over work stands, and whether it ended with nobody having looked. A question or a running turn comes
/// before what was last written down.
fn state_of(
    asks: bool,
    running: bool,
    failed: bool,
    handed: Option<&Handed>,
) -> (&'static str, bool) {
    let state = match (asks, running, handed.map(|h| h.stands)) {
        (true, ..) => "needsYou",
        (_, true, _) | (_, _, Some(Stands::Going)) => "running",
        (_, _, Some(Stands::Failed)) => "failed",
        (_, _, Some(Stands::Stopped)) => "stopped",
        (_, _, None) if failed => "failed",
        _ => "done",
    };
    (state, handed.map_or(failed, |h| h.fresh))
}

struct Folders {
    projects: Vec<(vivianne_projects::jobs::Folder, PathBuf)>,
}

impl Folders {
    fn now() -> Self {
        let worker = work::id().unwrap_or_default();
        let mut projects = work::projects_of(&worker);
        projects.retain(|(_, path)| !super::owns(path));
        Self { projects }
    }

    fn name_of(&self, folder: &str) -> Option<String> {
        let found = self.projects.iter().find(|(_, p)| p == Path::new(folder));
        found.map(|(f, _)| f.name.clone())
    }
}

pub async fn page() -> SuperbotPage {
    let seen = account::seen().await;
    let app = current();
    let app = app.as_ref();
    let folders = Folders::now();
    let (mut conversations, mut works) = (Vec::new(), Vec::new());
    for (folder, thread) in store::list_everywhere() {
        let chat = opened(app, &thread.id);
        let running = chat.as_ref().is_some_and(|c| c.is_running());
        let origin = thread.origin;
        let from = if origin.by == By::SuperbotHere {
            "here"
        } else {
            "phone"
        };
        if origin.bot {
            if conversations.len() < MOST_TALKS {
                conversations.push(Talk {
                    title: if thread.title.is_empty() {
                        "Conversation".to_owned()
                    } else {
                        thread.title
                    },
                    id: thread.id,
                    at: thread.updated_at.saturating_mul(1000),
                    from,
                    running,
                });
            }
            continue;
        }
        let superbots = matches!(origin.by, By::SuperbotHere | By::SuperbotPhone);
        if (!superbots && origin.handed.is_none()) || works.len() >= MOST_WORKS {
            continue;
        }
        let ask = chat.as_ref().and_then(|c| asking(c));
        let handed = origin.handed.as_ref();
        let (state, fresh) = state_of(ask.is_some(), running, origin.failed, handed);
        works.push(Work {
            title: thread.title,
            at: thread.updated_at.saturating_mul(1000),
            state,
            from: if handed.is_some() { "here" } else { from },
            place: "this computer".to_owned(),
            project: folders.name_of(&folder),
            model: chat.as_ref().map(|c| c.model().1),
            thinking: handed.and_then(|h| h.thinking.clone()),
            thread: Some(thread.id.clone()),
            id: thread.id,
            said: handed.and_then(|h| h.said.clone()),
            pull: origin.pull.map(|p| PullSeen {
                number: p.number,
                state: p.state,
            }),
            ask,
            fresh,
        });
    }
    let mut places = vec![Place {
        id: HERE.to_owned(),
        name: "This computer".to_owned(),
        kind: "here",
        why: None,
    }];
    let me = work::id().unwrap_or_default();
    let elsewhere = |live: bool| {
        Some(
            if live {
                "from your phone only, for now"
            } else {
                "offline"
            }
            .to_owned(),
        )
    };
    places.extend(
        seen.workers
            .iter()
            .filter(|w| w.id != me && !w.cloud)
            .map(|w| Place {
                id: w.id.clone(),
                name: w.name.clone(),
                kind: "computer",
                why: elsewhere(w.live),
            }),
    );
    let cloud = seen.workers.iter().find(|w| w.cloud);
    places.push(Place {
        id: "cloud".to_owned(),
        name: "Cloud".to_owned(),
        kind: "cloud",
        why: cloud.map_or_else(|| Some("not set up yet".to_owned()), |w| elsewhere(w.live)),
    });
    let projects = folders
        .projects
        .iter()
        .map(|(folder, path)| Project {
            id: folder.id.clone(),
            name: folder.name.clone(),
            places: vec![HERE],
            threads: store::list(&path.display().to_string())
                .into_iter()
                .filter(|t| !t.origin.bot && !t.title.is_empty())
                .take(MOST_THREADS)
                .map(|t| Thread {
                    id: t.id,
                    title: t.title,
                })
                .collect(),
        })
        .collect();
    let models = account::seats()
        .into_iter()
        .flat_map(|seat| {
            let (id, name) = (seat.id, seat.name);
            seat.models.into_iter().map(move |model| HandModel {
                seat: id.clone(),
                seat_name: name.clone(),
                id: model.id,
                name: model.name,
                thinking: model.thinking,
                places: vec![HERE],
            })
        })
        .collect();
    SuperbotPage {
        blocked: if seen.signed_out {
            Some("signedOut")
        } else if sync::is_on() {
            None
        } else {
            Some("syncOff")
        },
        problem: seen.problem,
        key: key(),
        conversations,
        works,
        places,
        projects,
        models,
    }
}

fn app() -> Result<Arc<App>, String> {
    current().ok_or_else(|| "Vivianne is still starting.".to_owned())
}

/// Opens one of its conversations, or one nothing has been said in yet. The thread's id.
///
/// # Errors
/// There is no such conversation, or no model is set up.
pub fn open(id: Option<&str>) -> Result<String, String> {
    let thread = app()?.open_superbot(id)?.thread_id();
    // The window starts its pickers afresh on opening one, so what was picked before must not go on unseen.
    let mut hands = HANDS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(all) = hands.as_mut() {
        all.remove(&thread);
    }
    Ok(thread)
}

/// The person's answer to what a piece of work asks. One answered already, on the phone say, is left as it is.
///
/// # Errors
/// The work is not running here, or the word is not an answer.
pub fn answer(work: &str, ask: &str, say: &str) -> Result<(), String> {
    let allow = match say {
        "allow" => true,
        "refuse" => false,
        _ => return Err("That cannot be allowed for the whole job here.".to_owned()),
    };
    let chat = app()?
        .thread(work)
        .ok_or("That work is not running here.")?;
    if asking(&chat).is_some_and(|waiting| waiting.id == ask) {
        chat.answer(ask, allow);
    }
    Ok(())
}

/// # Errors
/// The work is not open here.
pub fn stop(work: &str) -> Result<(), String> {
    let chat = app()?
        .thread(work)
        .ok_or("That work is not running here.")?;
    chat.cancel();
    Ok(())
}

/// What ended needs nothing more.
///
/// # Errors
/// There is no such thread.
pub fn settle(work: &str) -> Result<(), String> {
    store::change_origin(work, |origin| {
        origin.failed = false;
        if let Some(handed) = &mut origin.handed {
            handed.fresh = false;
        }
    })
}
