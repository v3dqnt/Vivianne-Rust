//! Which service is used and signing in to it. The service is hosted; its address and an operator's token are
//! behind the settings button.

use std::sync::Arc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, px};
use vivianne_hub_client::signin::Attempt;
use vivianne_hub_client::{Client, Error, Http, Transport, config};

use super::ui::{card, muted, title};
use super::{ExploreView, Runner, Service};

/// The host a sign-in page is on, to be shown before it is opened.
pub fn host_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

fn service(address: &str, token: Option<String>) -> Result<Service, String> {
    let http: Arc<dyn Transport> = Arc::new(Http::new(address)?);
    Ok(Client::new(http, token))
}

/// What connecting found.
struct Ready {
    address: String,
    token: Option<String>,
}

/// The service (the saved one, or the hosted one) and the token kept for it. `None` when the saved address is unusable.
async fn prepare() -> Result<Option<Ready>, String> {
    let Some(address) = config::address() else {
        return Ok(None);
    };
    let token = config::token(&address).await?;
    Ok(Some(Ready { address, token }))
}

impl ExploreView {
    /// Reads your memberships for the sidebar, only if you have signed in before: nothing is sent otherwise.
    pub fn connect_if_signed_in(&mut self, cx: &mut Context<Self>) {
        if self.runner != Runner::App || self.service.is_some() {
            return;
        }
        self.run(
            prepare(),
            |view, ready, cx| {
                if let Ok(Some(ready)) = ready
                    && ready.token.is_some()
                {
                    view.use_service(&ready.address, ready.token, cx);
                }
            },
            cx,
        );
    }

    /// Connects, then reads the lists. Called each time the page is opened.
    pub fn open_page(&mut self, cx: &mut Context<Self>) {
        // A stand-in service (a test) has nothing to prepare.
        if self.runner != Runner::App || self.service.is_some() {
            self.refresh(cx);
            return;
        }
        self.run(
            prepare(),
            |view, ready, cx| match ready {
                Ok(Some(ready)) => view.use_service(&ready.address, ready.token, cx),
                // Nothing set up: ask for the address instead of waiting.
                Ok(None) => view.connecting = true,
                Err(why) => view.problem = Some(format!("Couldn't open shared projects: {why}")),
            },
            cx,
        );
    }

    fn use_service(&mut self, address: &str, token: Option<String>, cx: &mut Context<Self>) {
        match service(address, token) {
            Ok(made) => {
                self.service = Some(made);
                self.address = Some(address.to_owned());
                self.user = None;
                self.name = None;
                self.sign_in = None;
                self.waiting = None;
                self.open = None;
                self.form = None;
                self.listings.clear();
                self.connecting = false;
                self.refresh(cx);
            }
            Err(why) => self.problem = Some(why),
        }
    }

    /// Saves what was typed and connects. An empty token keeps the one saved for that address.
    fn connect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut typed = self.address_input.read(cx).value().to_string();
        // Adding or changing a token for the service already in use needs no retyping.
        if typed.trim().is_empty() {
            typed = self.address.clone().unwrap_or_default();
        }
        let address = match config::check_address(&typed) {
            Ok(address) => address,
            Err(why) => {
                self.problem = Some(why);
                cx.notify();
                return;
            }
        };
        let token = self.token_input.read(cx).value().trim().to_owned();
        // The token is not left on the screen.
        self.token_input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.save_and_use(address, token, cx);
    }

    fn save_and_use(&mut self, address: String, token: String, cx: &mut Context<Self>) {
        self.clear_messages();
        self.service = None;
        self.run(
            async move {
                config::save_address(&address).await?;
                if !token.is_empty() {
                    config::save_token(&address, Some(&token)).await?;
                }
                prepare().await
            },
            |view, ready, cx| match ready {
                Ok(Some(ready)) => view.use_service(&ready.address, ready.token, cx),
                Ok(None) => view.problem = Some("That address wasn't saved.".to_owned()),
                Err(why) => view.problem = Some(format!("Couldn't save the connection: {why}")),
            },
            cx,
        );
    }

    /// Asks the service how to sign in, while signed out. Not offering it is not a problem.
    pub(super) fn load_sign_in(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone().filter(|s| !s.signed_in()) else {
            return;
        };
        self.run(
            async move { service.sign_in_settings().await },
            |view, found, _| match found {
                Ok(settings) => view.sign_in = Some(settings),
                Err(Error::NotFound) => view.sign_in = None,
                Err(error) => view.problem = Some(format!("Couldn't load sign-in: {error}")),
            },
            cx,
        );
    }

    /// Listens on this machine, opens the browser, and keeps the token the service answers with.
    pub(super) fn browser_sign_in(&mut self, cx: &mut Context<Self>) {
        let (Some(settings), Some(service), Some(address)) = (
            self.sign_in.clone(),
            self.service.clone(),
            self.address.clone(),
        ) else {
            return;
        };
        self.clear_messages();
        self.run(
            async move { Attempt::begin(&settings).await },
            move |view, begun, cx| {
                let attempt = match begun {
                    Ok(attempt) => attempt,
                    Err(why) => {
                        view.problem = Some(why);
                        return;
                    }
                };
                let (stop, stopped) = futures::channel::oneshot::channel::<()>();
                view.waiting = Some((attempt.url.clone(), stop));
                cx.open_url(&attempt.url);
                let asked = address.clone();
                view.run(
                    async move {
                        let finishing = Box::pin(attempt.finish(&service));
                        let done = match futures::future::select(finishing, stopped).await {
                            futures::future::Either::Left((done, _)) => done?,
                            futures::future::Either::Right(_) => return Ok(None),
                        };
                        config::save_token(&address, Some(&done.token)).await?;
                        config::token(&address).await.map(Some)
                    },
                    move |view, signed: Result<Option<Option<String>>, String>, cx| {
                        // The person may have moved to another service meanwhile.
                        if view.address.as_deref() != Some(asked.as_str()) {
                            return;
                        }
                        match signed {
                            // Cancelled: nothing to say.
                            Ok(None) => return,
                            Ok(Some(token)) => {
                                view.use_service(&asked, token, cx);
                                view.notice = Some("You're signed in.".to_owned());
                            }
                            Err(why) => view.problem = Some(why),
                        }
                        view.waiting = None;
                    },
                    cx,
                );
            },
            cx,
        );
    }

    pub(super) fn sign_out(&mut self, cx: &mut Context<Self>) {
        let Some(address) = self.address.clone() else {
            return;
        };
        let service = self.service.clone();
        self.run(
            async move {
                let ended = match &service {
                    Some(service) => service.sign_out().await,
                    None => Ok(()),
                };
                // Forgotten here even when the service can't be told.
                config::save_token(&address, None).await?;
                Ok::<_, String>((address, ended))
            },
            |view, done, cx| match done {
                Ok((address, ended)) => {
                    view.use_service(&address, None, cx);
                    if let Err(error) = ended
                        && error != Error::SignedOut
                    {
                        view.problem = Some(format!(
                            "Signed out here, but the service wasn't told: {error}"
                        ));
                    }
                }
                Err(why) => view.problem = Some(format!("Couldn't sign out: {why}")),
            },
            cx,
        );
    }

    pub(super) fn connection_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let now = match &self.address {
            Some(address) => format!("Now using: {address}"),
            None => "Not connected.".to_owned(),
        };
        card()
            .child(title("Where shared projects live"))
            .child(muted(now))
            .child(Input::new(&self.address_input))
            .child(Input::new(&self.token_input).mask_toggle())
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("explore-connect")
                            .primary()
                            .small()
                            .label("Connect")
                            .on_click(cx.listener(|view, _, window, cx| view.connect(window, cx))),
                    )
                    .when(
                        self.address.as_deref() != Some(config::DEFAULT_ADDRESS),
                        |row| {
                            row.child(
                                Button::new("explore-default")
                                    .ghost()
                                    .small()
                                    .label("Use the default service")
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        let address = config::DEFAULT_ADDRESS.to_owned();
                                        view.save_and_use(address, String::new(), cx);
                                    })),
                            )
                        },
                    ),
            )
    }
}
