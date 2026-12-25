//! Everything an interface may ask of the page, as one value it can send.

use serde::Deserialize;
use vivianne_projects::page::{MediaKind, WriteChange};

use super::{Action, Draft, Explore, Front, Section};

#[derive(Deserialize)]
#[serde(tag = "call", rename_all = "camelCase")]
pub enum Command {
    Open,
    ConnectIfSignedIn,
    Refresh,
    Search {
        text: String,
        category: String,
    },
    More,
    Front {
        front: Front,
    },
    ToggleConnecting,
    Show {
        id: String,
    },
    Section {
        section: Section,
    },
    Back,
    Connect {
        address: String,
        token: String,
    },
    UseDefault,
    BeginSignIn,
    FinishSignIn,
    CancelSignIn,
    SignOut,
    /// Sends the name and bio kept here to the account, after a change here.
    PushProfile,
    Act {
        action: Action,
        confirmed: bool,
    },
    NewProject,
    EditProject,
    CancelForm,
    Submit {
        draft: Draft,
    },
    /// A picture file the person picked, as the project's icon or a screenshot.
    UploadMedia {
        kind: MediaKind,
        path: String,
        #[serde(default)]
        caption: String,
    },
    AddVideo {
        url: String,
        #[serde(default)]
        caption: String,
    },
    RemoveMedia {
        id: String,
    },
    /// A new changelog entry, or a rewrite of `id`.
    WriteChange {
        #[serde(default)]
        id: Option<String>,
        version: String,
        #[serde(rename = "releasedOn")]
        released_on: String,
        notes: String,
    },
    RemoveChange {
        id: String,
    },
    /// Changes to the page go into a draft from here on.
    StartEditing,
    /// The page as it will look, without the controls.
    StopEditing,
    DiscardDraft,
    PublishDraft,
    /// The new-project form, filled in from a folder on this computer.
    PrepareFolder {
        path: String,
    },
    /// Your projects and friends, read again.
    Crowd,
    /// Asks `handle` to be friends, or accepts if they asked first.
    AskFriend {
        handle: String,
    },
    AcceptFriend {
        handle: String,
    },
    /// Declines, withdraws or unfriends.
    DropFriend {
        handle: String,
    },
    /// Tells the service which projects are on this computer. A write nothing on the page waits for, so it is asked
    /// for on its own after the page is up.
    SyncProjects,
    /// Looks people up by handle or name.
    FindPeople {
        query: String,
    },
    /// Opens one person's page.
    ShowPerson {
        handle: String,
    },
    ClosePerson,
    /// A reviewer's answer for a held project.
    Decide {
        id: String,
        approve: bool,
        #[serde(default)]
        note: String,
    },
}

// By hand: `Connect` carries a token.
impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Command").finish_non_exhaustive()
    }
}

impl Explore {
    /// # Errors
    /// A change that asks first was not confirmed.
    pub async fn run(&self, command: Command) -> Result<(), String> {
        match command {
            Command::Open => self.open_page().await,
            Command::ConnectIfSignedIn => self.connect_if_signed_in().await,
            Command::Refresh => self.refresh().await,
            Command::Crowd => self.load_crowd().await,
            Command::AskFriend { handle } => {
                self.change_friend(super::FriendChange::Ask, &handle).await;
            }
            Command::AcceptFriend { handle } => {
                self.change_friend(super::FriendChange::Accept, &handle)
                    .await;
            }
            Command::DropFriend { handle } => {
                self.change_friend(super::FriendChange::Drop, &handle).await;
            }
            Command::SyncProjects => self.sync_pc_projects().await,
            Command::FindPeople { query } => self.find_people(&query).await,
            Command::ShowPerson { handle } => self.show_person(&handle).await,
            Command::ClosePerson => self.close_person(),
            Command::Search { text, category } => self.search(&text, &category).await,
            Command::More => self.more().await,
            Command::Front { front } => self.set_front(front),
            Command::ToggleConnecting => self.toggle_connecting(),
            Command::Show { id } => self.show(&id).await,
            Command::Section { section } => self.pick_section(section).await,
            Command::Back => self.back(),
            Command::Connect { address, token } => self.connect(&address, &token).await,
            Command::UseDefault => self.use_default().await,
            Command::BeginSignIn => self.begin_sign_in().await,
            Command::FinishSignIn => self.finish_sign_in().await,
            Command::CancelSignIn => self.cancel_sign_in(),
            Command::SignOut => self.sign_out().await,
            Command::PushProfile => self.push_profile().await,
            Command::Act { action, confirmed } => self.act(action, confirmed).await?,
            Command::NewProject => self.new_project(),
            Command::EditProject => self.edit_project(),
            Command::CancelForm => self.cancel_form(),
            Command::Submit { draft } => self.submit(draft).await,
            Command::UploadMedia {
                kind,
                path,
                caption,
            } => {
                if kind == MediaKind::Video {
                    return Err("a video is added as a link".to_owned());
                }
                self.upload_media(kind, path, caption).await;
            }
            Command::AddVideo { url, caption } => self.add_video(url, caption).await,
            Command::RemoveMedia { id } => self.remove_media(id).await,
            Command::WriteChange {
                id,
                version,
                released_on,
                notes,
            } => {
                let entry = WriteChange {
                    version,
                    released_on,
                    notes,
                };
                self.write_change(id, entry).await;
            }
            Command::RemoveChange { id } => self.remove_change(id).await,
            Command::StartEditing => self.start_editing(),
            Command::StopEditing => self.stop_editing(),
            Command::DiscardDraft => self.discard_draft(),
            Command::PublishDraft => self.publish_draft().await,
            Command::PrepareFolder { path } => self.prepare_folder(path).await,
            Command::Decide { id, approve, note } => self.decide(id, approve, note).await,
        }
        Ok(())
    }
}
