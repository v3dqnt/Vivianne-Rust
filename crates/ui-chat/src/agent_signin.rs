//! Handing a thread to a coding agent, and signing it in when a turn says it has to be. Picking an agent asks it
//! nothing: sign-in is set up once and remembered, and a turn that finds it gone brings it up here.

use std::rc::Rc;

use gpui_kit::{App, Context, Window};
use vivianne_providers::acp::{self, AuthKind, AuthMethod, AuthState};

use super::ChatView;
use super::items::{Item, NoticeKind};
use super::models::{AGENT_PROVIDER, ModelChoice};

impl ChatView {
    /// Hands the thread to a coding agent. Only what is known without starting it is looked at: that it is
    /// installed and set up.
    pub(super) fn use_coding_agent(
        &mut self,
        choice: &ModelChoice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = choice.id.clone();
        let Some(answer) = crate::backend::spawn(async move { acp::usable(&id).await.map(drop) })
        else {
            self.push_item(
                Item::Notice(
                    "Coding agents aren't available: the app's services didn't start.".to_owned(),
                ),
                cx,
            );
            self.show_selection(window, cx);
            return;
        };
        let choice = choice.clone();
        cx.spawn_in(window, async move |chat, cx| {
            let Ok(usable) = answer.await else { return };
            chat.update_in(cx, |chat, window, cx| match usable {
                Ok(()) => chat.switch_to_coding_agent(&choice, cx),
                Err(why) => {
                    chat.push_item(
                        Item::Alert(
                            NoticeKind::Error,
                            format!(
                                "Can't use {}: {why} Set it up in Settings, Providers, Coding agents.",
                                choice.name
                            ),
                        ),
                        cx,
                    );
                    chat.show_selection(window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// A turn failed. If a coding agent said it isn't signed in, signing in starts from here.
    pub(super) fn offer_sign_in(&mut self, error: &str, cx: &mut Context<Self>) {
        if self.selection.provider != AGENT_PROVIDER || !acp::says_sign_in(error) {
            return;
        }
        let id = self.selection.model.clone();
        let name = self
            .models
            .iter()
            .find(|m| m.provider == AGENT_PROVIDER && m.id == id)
            .map_or_else(|| id.clone(), |m| m.name.clone());
        let ask = id.clone();
        let Some(answer) = crate::backend::spawn(async move { acp::sign_in_options(&ask).await })
        else {
            return;
        };
        cx.spawn(async move |chat, cx| {
            let Ok(methods) = answer.await else { return };
            chat.update(cx, |chat, cx| match methods {
                Ok(methods) => chat.start_sign_in(&id, &name, &methods, cx),
                Err(why) => chat.push_item(
                    Item::Alert(NoticeKind::Error, format!("Can't sign in to {name}: {why}")),
                    cx,
                ),
            })
            .ok();
        })
        .detach();
    }

    /// Signs in the way the agent offers: its command in a window with a terminal, or the browser it opens.
    fn start_sign_in(
        &mut self,
        id: &str,
        name: &str,
        methods: &[AuthMethod],
        cx: &mut Context<Self>,
    ) {
        let terminal = methods.iter().find_map(|m| {
            (m.kind == AuthKind::Terminal)
                .then(|| m.command.clone())
                .flatten()
        });
        let browser = methods.iter().find(|m| m.kind == AuthKind::Agent);
        if let Some(command) = terminal {
            self.push_item(
                Item::Notice(format!(
                    "{name} needs you to sign in. A window is opening to do it."
                )),
                cx,
            );
            let chat = cx.entity().downgrade();
            let signed_in = format!("{name} is signed in. Send your message again.");
            let done: Rc<dyn Fn(&mut App)> = Rc::new(move |cx| {
                let _ = chat.update(cx, |chat, cx| {
                    chat.push_item(Item::Notice(signed_in.clone()), cx);
                });
            });
            crate::signin::open(id, name, &command, done, cx);
        } else if let Some(method) = browser {
            self.push_item(
                Item::Notice(format!(
                    "{name} needs you to sign in. Finish in the browser window that opens."
                )),
                cx,
            );
            self.sign_in_with_browser(id, name, &method.id, cx);
        } else {
            self.push_item(
                Item::Notice(format!(
                    "{name} needs you to sign in, and offers no way Vivianne can run. Sign in to it once in a terminal."
                )),
                cx,
            );
        }
    }

    /// Runs the agent's own sign-in, which opens a browser, and says how it went.
    fn sign_in_with_browser(&mut self, id: &str, name: &str, method: &str, cx: &mut Context<Self>) {
        let (id, name, method) = (id.to_owned(), name.to_owned(), method.to_owned());
        let ask = id.clone();
        let Some(answer) =
            crate::backend::spawn(async move { acp::sign_in(&ask, &method).await })
        else {
            return;
        };
        cx.spawn(async move |chat, cx| {
            let Ok(result) = answer.await else { return };
            crate::backend::note_sign_in(&id, &result);
            let said = match result {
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
            };
            chat.update(cx, |chat, cx| chat.push_item(said, cx)).ok();
        })
        .detach();
    }
}
