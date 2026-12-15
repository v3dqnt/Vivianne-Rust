//! The Pair page: working on one folder's project with a partner. Before it is paired, how to pair it; after, the
//! connection, the talk between the two people, and what each side's agent has been doing. What the partner wrote
//! was cleaned when it arrived; an interface draws it as plain text.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::mpsc::UnboundedSender;
use vivianne_multiplayer::collab::{self, Store};
use vivianne_multiplayer::invites::{self, Book, Offer, Pending};
use vivianne_multiplayer::{ChatEntry, Multiplayer, Status};
use vivianne_runtime::projects::{self, Project};

/// The newest of what the agents did that is shown.
const ACTIVITY_SHOWN: usize = 40;
/// How long between looks for a connection that is not up yet.
const LOOK_AGAIN: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub who: String,
    pub text: String,
}

/// One person on the project, and whether they are here now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub name: String,
    pub you: bool,
    /// `online`, `connecting` or `offline`.
    pub presence: &'static str,
    /// A word on it: "Online", "Connecting…", "Offline · last synced …".
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pairing {
    /// You first, then the partner, when the project is paired.
    pub members: Vec<Member>,
    pub paired: bool,
    /// The code to give your partner; `None` while the connection is starting.
    pub my_code: Option<String>,
    pub status: String,
    /// `good`, `busy`, `bad` or `idle`.
    pub tone: &'static str,
    pub connected: bool,
    pub notes: Vec<String>,
    /// The partner's latest commits change files that run code and wait for the person to allow them.
    pub held_merge: bool,
    pub chat: Vec<Said>,
    pub activity: Vec<String>,
    pub last_sync: Option<String>,
    pub usage: String,
    pub problem: Option<String>,
    /// Invitations waiting to be used, never their secrets.
    pub invites: Vec<Pending>,
    /// The link just made, shown once so it can be copied.
    pub link: Option<String>,
    /// The folder's name, what an invitation calls the project.
    pub project: String,
}

fn status_line(status: &Status) -> (String, &'static str) {
    match status {
        Status::Connected {
            peer_display_name, ..
        } => (
            format!(
                "Connected to {}",
                peer_display_name.as_deref().unwrap_or("your partner")
            ),
            "good",
        ),
        Status::Connecting => ("Connecting…".to_owned(), "busy"),
        Status::Failed { reason } => (reason.clone(), "bad"),
        Status::Disconnected => ("Not connected".to_owned(), "idle"),
    }
}

/// What each side's agent did, newest first.
fn feed(store: &Store) -> Vec<String> {
    let mine = store
        .my_activity
        .iter()
        .map(|e| (e.at, collab::entry_line(e), "You"));
    let theirs = store
        .peer_activity
        .iter()
        .map(|e| (e.at, collab::entry_line(e), "Partner"));
    let mut feed: Vec<_> = mine.chain(theirs).collect();
    feed.sort_by_key(|f| std::cmp::Reverse(f.0));
    feed.into_iter()
        .take(ACTIVITY_SHOWN)
        .map(|(_, line, who)| format!("{who}{}", line.trim_start_matches('-')))
        .collect()
}

/// What the partner has spent on the project, in dollars, over the days that are known.
fn usage_line(store: &Store) -> String {
    if store.peer_usage.is_empty() {
        return "Partner's usage: not reported yet".to_owned();
    }
    let theirs: f64 = store.peer_usage.values().map(|d| d.cost).sum();
    format!("Partner's usage on this project: ${theirs:.2}")
}

fn of(
    project: Option<&Project>,
    my_code: Option<String>,
    status: &Status,
    chat: Vec<ChatEntry>,
    store: &Store,
    problem: Option<String>,
) -> Pairing {
    let partner = project
        .and_then(Project::pairing)
        .and_then(|p| p.peer_display_name)
        .unwrap_or_else(|| "your partner".to_owned());
    let (line, tone) = status_line(status);
    let mut members = vec![Member {
        name: "You".to_owned(),
        you: true,
        presence: if my_code.is_some() {
            "online"
        } else {
            "offline"
        },
        detail: if my_code.is_some() {
            "Online".to_owned()
        } else {
            "Offline: no network".to_owned()
        },
    }];
    if let Some(pairing) = project.and_then(Project::pairing) {
        let (presence, detail) = match status {
            Status::Connected { peer_id, .. } if *peer_id == pairing.peer_id => {
                ("online", "Online".to_owned())
            }
            Status::Connecting => ("connecting", "Connecting…".to_owned()),
            _ => (
                "offline",
                store.last_sync.as_ref().map_or_else(
                    || "Offline".to_owned(),
                    |at| format!("Offline · last synced {at}"),
                ),
            ),
        };
        let name = match status {
            Status::Connected {
                peer_display_name: Some(n),
                ..
            } => n.clone(),
            _ => partner.clone(),
        };
        members.push(Member {
            name,
            you: false,
            presence,
            detail,
        });
    }
    Pairing {
        members,
        paired: project.is_some(),
        my_code,
        status: line,
        tone,
        connected: matches!(status, Status::Connected { .. }),
        notes: store.notes.iter().map(|n| n.text.clone()).collect(),
        held_merge: store.held_merge,
        chat: chat
            .into_iter()
            .map(|e| Said {
                who: if e.from_peer {
                    partner.clone()
                } else {
                    "You".to_owned()
                },
                text: e.text,
            })
            .collect(),
        activity: feed(store),
        last_sync: store.last_sync.clone(),
        usage: usage_line(store),
        problem,
        invites: Vec::new(),
        link: None,
        project: String::new(),
    }
}

fn connection() -> Option<Arc<Multiplayer>> {
    vivianne_multiplayer::global()
}

/// The Pair page of one folder.
#[derive(Debug)]
pub struct PairPage {
    folder: PathBuf,
    /// What is wrong with the last thing tried, in words.
    problem: Mutex<Option<String>>,
    link: Mutex<Option<String>>,
}

impl PairPage {
    #[must_use]
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            problem: Mutex::new(None),
            link: Mutex::new(None),
        }
    }

    fn label(&self) -> String {
        self.folder.file_name().map_or_else(
            || "this project".to_owned(),
            |n| n.to_string_lossy().into_owned(),
        )
    }

    /// Makes an invitation link for this folder's project; it is shown on the page until the page is left.
    pub async fn invite(&self, name: &str) {
        let result = async {
            let mp =
                connection().ok_or("Multiplayer isn't running: it needs a network connection.")?;
            if !name.trim().is_empty() {
                mp.set_display_name(Some(name.trim().to_owned())).await;
            }
            let who = mp.display_name().await.unwrap_or_default();
            // Only a remote with no password in it goes into a link.
            let remote = vivianne_tools::git::remote(&self.folder.display().to_string())
                .await
                .map(|r| invites::without_password(&r.url))
                .filter(|r| invites::valid_remote(r));
            let token = Book::default().create(
                &self.folder,
                &self.label(),
                chrono::Utc::now().timestamp(),
            )?;
            Ok::<_, String>(invites::web_link(&invites::link(
                &mp.my_id,
                &token,
                &who,
                &self.label(),
                remote.as_deref(),
            )))
        }
        .await;
        match result {
            Ok(link) => {
                *self.link.lock().unwrap_or_else(PoisonError::into_inner) = Some(link);
                self.said(Ok(()));
            }
            Err(why) => self.said(Err(why)),
        }
    }

    pub fn revoke(&self, id: &str) {
        let result = Book::default().revoke(id, chrono::Utc::now().timestamp());
        *self.link.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.said(result);
    }

    /// What a pasted link offers, to show before joining.
    ///
    /// # Errors
    /// It is not a good invitation link.
    pub fn preview(link: &str) -> Result<Offer, String> {
        invites::parse(link)
    }

    /// Joins the project a link invites to: pairs this folder with the inviter, then dials them with the secret.
    pub async fn join(&self, name: &str, link: &str) {
        let offer = match invites::parse(link) {
            Ok(offer) => offer,
            Err(why) => return self.said(Err(why)),
        };
        let (folder, code, who, remote) = (
            self.folder.clone(),
            offer.code.clone(),
            offer.name.clone(),
            offer.remote.clone(),
        );
        let paired = tokio::task::spawn_blocking(move || {
            projects::pair(&folder, &code, Some(&who), remote.as_deref()).map(drop)
        })
        .await
        .unwrap_or_else(|_| Err("Joining didn't finish.".to_owned()));
        if let Err(why) = paired {
            return self.said(Err(why));
        }
        let result = async {
            let mp =
                connection().ok_or("Multiplayer isn't running: it needs a network connection.")?;
            if !name.trim().is_empty() {
                mp.set_display_name(Some(name.trim().to_owned())).await;
            }
            mp.join(&offer.code, &offer.token).await
        }
        .await;
        self.said(result);
    }

    fn said(&self, result: Result<(), String>) {
        *self.problem.lock().unwrap_or_else(PoisonError::into_inner) = result.err();
    }

    fn project(&self) -> Option<Project> {
        projects::paired_at(&self.folder)
    }

    /// Reads what is shown from where it is kept.
    pub async fn read(&self) -> Pairing {
        let project = self.project();
        let store = project
            .as_ref()
            .map(|p| collab::read(&p.id))
            .unwrap_or_default();
        let (code, status, chat) = match connection() {
            Some(mp) => (
                Some(mp.my_id.clone()),
                mp.status().await,
                mp.chat_log().await,
            ),
            None => (None, Status::Disconnected, Vec::new()),
        };
        let problem = self
            .problem
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut page = of(project.as_ref(), code, &status, chat, &store, problem);
        page.invites = Book::default().pending(chrono::Utc::now().timestamp());
        page.link = self
            .link
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|_| !page.invites.is_empty());
        page.project = self.label();
        page
    }

    /// Pairs the folder's project with the partner whose code was typed, then connects.
    pub async fn pair(&self, name: &str, code: &str, remote: &str) {
        let (folder, code, remote) = (
            self.folder.clone(),
            code.trim().to_owned(),
            remote.trim().to_owned(),
        );
        // It writes files and runs git.
        let paired = tokio::task::spawn_blocking(move || {
            projects::pair(&folder, &code, None, Some(&remote)).map(drop)
        })
        .await
        .unwrap_or_else(|_| Err("Pairing didn't finish.".to_owned()));
        match paired {
            Ok(()) => self.connect(name).await,
            Err(why) => self.said(Err(why)),
        }
    }

    /// Connects to the paired partner, under `name` when one is given.
    pub async fn connect(&self, name: &str) {
        let Some(code) = self
            .project()
            .as_ref()
            .and_then(Project::pairing)
            .map(|p| p.peer_id)
        else {
            return;
        };
        let result = async {
            let mp =
                connection().ok_or("Multiplayer isn't running: it needs a network connection.")?;
            if !name.trim().is_empty() {
                mp.set_display_name(Some(name.trim().to_owned())).await;
            }
            mp.connect(&code).await
        }
        .await;
        self.said(result);
    }

    pub async fn disconnect(&self) {
        if let Some(mp) = connection() {
            mp.disconnect().await;
        }
    }

    pub async fn send(&self, text: &str) {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let result = async {
            connection()
                .ok_or("Not connected.".to_owned())?
                .send_chat(text)
                .await
        }
        .await;
        self.said(result);
    }

    /// The person looked at the partner's held commits and lets them in.
    pub async fn allow_merge(&self) {
        let (Some(mp), Some(paired)) = (connection(), self.project().and_then(super::paired))
        else {
            return;
        };
        mp.allow_partner_merge(&paired).await;
    }

    pub fn dismiss_notes(&self) {
        if let Some(project) = self.project() {
            collab::with_store(&project.id, |s| s.notes.clear());
        }
    }

    /// Says each time something shown may have changed, until nobody listens. The connection opens in the
    /// background at start, so this waits for it if it is not there yet.
    pub async fn watch(changed: UnboundedSender<()>) {
        let mp = loop {
            if let Some(mp) = connection() {
                break mp;
            }
            tokio::time::sleep(LOOK_AGAIN).await;
            if changed.is_closed() {
                return;
            }
        };
        let mut events = mp.subscribe();
        if changed.send(()).is_err() {
            return;
        }
        loop {
            tokio::select! {
                () = changed.closed() => return,
                event = events.recv() => if event.is_err() || changed.send(()).is_err() { return },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unpaired_folder_has_nothing_to_show_yet() {
        let page = of(
            None,
            None,
            &Status::Disconnected,
            Vec::new(),
            &Store::default(),
            None,
        );
        assert!(!page.paired && !page.connected && page.my_code.is_none());
        assert_eq!((page.status.as_str(), page.tone), ("Not connected", "idle"));
        assert_eq!(page.usage, "Partner's usage: not reported yet");
    }

    #[test]
    fn the_talk_says_who_said_what() {
        let chat = vec![
            ChatEntry {
                from_peer: true,
                text: "hi".into(),
                at: 1,
            },
            ChatEntry {
                from_peer: false,
                text: "hello".into(),
                at: 2,
            },
        ];
        let status = Status::Connected {
            peer_id: "p".into(),
            peer_display_name: Some("Ann".into()),
        };
        let page = of(None, None, &status, chat, &Store::default(), None);
        assert_eq!(page.status, "Connected to Ann");
        let who: Vec<_> = page.chat.iter().map(|s| s.who.as_str()).collect();
        assert_eq!(who, ["your partner", "You"]);
    }
}
