//! A coding agent whose turn failed because it is not signed in: signing in starts from the conversation.

use std::sync::Arc;

use serde::Serialize;
use vivianne_providers::acp::{self, AuthKind, AuthMethod, AuthState};

use super::{Chat, ChatUpdate, State};
use crate::chat::items::{Item, NoticeKind};
use crate::chat::models::AGENT_PROVIDER;
use crate::settings::providers::agents;

/// The agent's own sign-in command, for an interface to run in a terminal. It then asks the agent now and then
/// whether it is signed in, and says so with `signed_in`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SignIn {
    pub agent: String,
    pub name: String,
    pub command: String,
}

/// The way an agent can be signed in from here.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    Terminal(String),
    Browser(String),
    Nothing,
}

fn way(methods: &[AuthMethod]) -> Way {
    let terminal = methods.iter().find_map(|m| {
        (m.kind == AuthKind::Terminal)
            .then(|| m.command.clone())
            .flatten()
    });
    let browser = methods.iter().find(|m| m.kind == AuthKind::Agent);
    match (terminal, browser) {
        (Some(command), _) => Way::Terminal(command),
        (None, Some(method)) => Way::Browser(method.id.clone()),
        (None, None) => Way::Nothing,
    }
}

fn announced(name: &str, way: &Way) -> String {
    match way {
        Way::Terminal(_) => format!("{name} needs you to sign in. A window is opening to do it."),
        Way::Browser(_) => {
            format!("{name} needs you to sign in. Finish in the browser window that opens.")
        }
        Way::Nothing => format!(
            "{name} needs you to sign in, and offers no way Vivianne can run. Sign in to it once in a terminal."
        ),
    }
}

fn ended(name: &str, result: Result<AuthState, String>) -> Item {
    match result {
        Ok(AuthState::SignedIn) => {
            Item::Notice(format!("{name} is signed in. Send your message again."))
        }
        Ok(AuthState::NeedsSignIn(_)) => Item::Notice(format!(
            "{name} still isn't signed in. Send a message to try again."
        )),
        Ok(AuthState::Failed(why)) | Err(why) => Item::Alert(
            NoticeKind::Error,
            format!("Signing in to {name} failed: {why}"),
        ),
    }
}

impl Chat {
    /// Starts signing in when a failed turn says the thread's coding agent has to.
    pub(super) fn offer_sign_in(self: &Arc<Self>, state: &State, error: &str) {
        if state.selection.provider != AGENT_PROVIDER || !acp::says_sign_in(error) {
            return;
        }
        let id = state.selection.model.clone();
        let name = state
            .models
            .iter()
            .find(|m| m.provider == AGENT_PROVIDER && m.id == id)
            .map_or_else(|| id.clone(), |m| m.name.clone());
        let chat = self.clone();
        self.runtime.spawn(async move {
            let methods = match acp::sign_in_options(&id).await {
                Ok(methods) => methods,
                Err(why) => {
                    chat.say(Item::Alert(
                        NoticeKind::Error,
                        format!("Can't sign in to {name}: {why}"),
                    ));
                    return;
                }
            };
            let way = way(&methods);
            chat.say(Item::Notice(announced(&name, &way)));
            match way {
                Way::Terminal(command) => chat.tell(ChatUpdate::SignIn(SignIn {
                    agent: id,
                    name,
                    command,
                })),
                Way::Browser(method) => {
                    let result = acp::sign_in(&id, &method).await;
                    agents::note_sign_in(&id, &result);
                    chat.say(ended(&name, result));
                }
                Way::Nothing => {}
            }
        });
    }

    /// The sign-in an interface ran in a terminal was found to have worked.
    pub fn signed_in(&self, name: &str) {
        self.say(ended(name, Ok(AuthState::SignedIn)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn method(kind: AuthKind, command: Option<&str>) -> AuthMethod {
        AuthMethod {
            id: "m".into(),
            name: "Sign in".into(),
            description: String::new(),
            kind,
            command: command.map(str::to_owned),
        }
    }

    #[test]
    fn a_command_is_preferred_to_the_browser() {
        let both = [
            method(AuthKind::Agent, None),
            method(AuthKind::Terminal, Some("agent login")),
        ];
        assert_eq!(way(&both), Way::Terminal("agent login".into()));
        assert_eq!(way(&both[..1]), Way::Browser("m".into()));
        assert_eq!(way(&[method(AuthKind::Terminal, None)]), Way::Nothing);
    }

    #[test]
    fn how_it_ended_is_said_in_the_conversation() {
        assert_eq!(
            ended("Agent", Ok(AuthState::SignedIn)),
            Item::Notice("Agent is signed in. Send your message again.".into())
        );
        assert!(matches!(
            ended("Agent", Err("no".into())),
            Item::Alert(NoticeKind::Error, _)
        ));
    }
}
