//! Which service to use and who you are there. The address is saved to your settings and the token to the system
//! keychain; sign-in with accounts is not built yet, so the token comes from whoever runs the service.

use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::component::{Disableable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, px};
use vivianne_hub_client::signin::Attempt;
use vivianne_hub_client::{Client, Error, Http, Transport, config};

use super::{ExploreView, Service};
use crate::theme::{self, color};

/// The host a sign-in page is on, to be shown before it is opened.
pub fn host_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or(rest)
}

fn service(address: &str, token: Option<String>) -> Result<Service, String> {
    let http: Arc<dyn Transport> = Arc::new(Http::new(address)?);
    Ok(Client::new(http, token))
}

impl ExploreView {
    /// Reads the saved connection, then the lists. Called each time the page is opened.
    pub fn open_page(&mut self, cx: &mut Context<Self>) {
        // A stand-in service (a test) has nothing saved to read.
        if self.runner != super::Runner::App || self.service.is_some() {
            self.refresh(cx);
            return;
        }
        self.run(
            async {
                let Some(address) = config::address() else {
                    return Ok(None);
                };
                let token = config::token(&address).await?;
                Ok::<_, String>(Some((address, token)))
            },
            |view, saved, cx| match saved {
                Ok(Some((address, token))) => view.use_service(&address, token, cx),
                Ok(None) => {}
                Err(why) => {
                    view.problem = Some(format!("Couldn't read the saved connection: {why}"));
                }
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
                self.sign_in = None;
                self.waiting = None;
                self.open = None;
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
        self.token_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.problem = None;
        self.run(
            async move {
                config::save_address(&address).await?;
                if !token.is_empty() {
                    config::save_token(&address, Some(&token)).await?;
                }
                let token = config::token(&address).await?;
                Ok::<_, String>((address, token))
            },
            |view, saved, cx| match saved {
                Ok((address, token)) => view.use_service(&address, token, cx),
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
                // This service has no sign-in: not a problem.
                Err(Error::NotFound) => view.sign_in = None,
                Err(error) => view.problem = Some(format!("Couldn't load sign-in: {error}")),
            },
            cx,
        );
    }

    /// Listens on this machine, opens the browser, and keeps the token the service answers with.
    fn browser_sign_in(&mut self, cx: &mut Context<Self>) {
        let (Some(settings), Some(service), Some(address)) = (
            self.sign_in.clone(),
            self.service.clone(),
            self.address.clone(),
        ) else {
            return;
        };
        self.problem = None;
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
                    move |view, signed, cx| {
                        // The person may have moved to another service meanwhile.
                        if view.address.as_deref() != Some(asked.as_str()) {
                            return;
                        }
                        match signed {
                            // Cancelled: nothing to say.
                            Ok(None) => return,
                            Ok(Some(token)) => view.use_service(&asked, token, cx),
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

    fn sign_out(&mut self, cx: &mut Context<Self>) {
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
                            "Forgotten here, but the service still holds the token: {error}"
                        ));
                    }
                }
                Err(why) => view.problem = Some(format!("Couldn't forget the token: {why}")),
            },
            cx,
        );
    }

    /// The browser sign-in, when the service offers it and no token is in use.
    fn browser_row(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let settings = self.sign_in.as_ref().filter(|_| self.user.is_none())?;
        let said = if self.waiting.is_some() {
            "Waiting for you to finish in the browser…".to_owned()
        } else {
            format!(
                "Opens {} in your browser.",
                host_of(&settings.authorize_endpoint)
            )
        };
        let again = self.waiting.as_ref().map(|(url, _)| url.clone());
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    Button::new("explore-browser-sign-in")
                        .primary()
                        .small()
                        .label("Sign in")
                        .disabled(self.waiting.is_some())
                        .on_click(cx.listener(|view, _, _, cx| view.browser_sign_in(cx))),
                )
                .child(div().text_color(color(theme::MUTED)).child(said))
                .children(again.map(|url| {
                    Button::new("explore-open-again")
                        .ghost()
                        .xsmall()
                        .label("Open the page again")
                        .on_click(move |_, _, cx| cx.open_url(&url))
                }))
                .when(self.waiting.is_some(), |row| {
                    row.child(
                        Button::new("explore-cancel-sign-in")
                            .ghost()
                            .xsmall()
                            .label("Cancel")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.waiting = None;
                                cx.notify();
                            })),
                    )
                }),
        )
    }

    pub(super) fn connection_form(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(14.0))
            .rounded(px(12.0))
            .bg(color(theme::SURFACE))
            .child(div().text_color(color(theme::TEXT)).child("Connect to a shared-projects service"))
            .child(div().whitespace_normal().text_color(color(theme::MUTED)).child(
                "Give its address. Browsing needs nothing else. To join projects, sign in, or add a token its operator gave you.",
            ))
            .children(self.browser_row(cx))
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
                    .when(self.user.is_some(), |row| {
                        row.child(
                            Button::new("explore-signout")
                                .ghost()
                                .small()
                                .label("Forget my token")
                                .on_click(cx.listener(|view, _, _, cx| view.sign_out(cx))),
                        )
                    }),
            )
    }
}
