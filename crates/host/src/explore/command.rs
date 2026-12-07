//! Everything an interface may ask of the page, as one value it can send.

use serde::Deserialize;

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
        }
        Ok(())
    }
}
