//! Which service to use and who you are there. The address is saved to your settings and the token to the system
//! keychain; sign-in with accounts is not built yet, so the token comes from whoever runs the service.

use std::sync::Arc;

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::Input;
use gpui_kit::prelude::*;
use gpui_kit::{Context, Window, div, px};
use vivianne_hub_client::{Client, Http, Transport, config};

use super::{ExploreView, Service};
use crate::theme::{self, color};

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

    fn sign_out(&mut self, cx: &mut Context<Self>) {
        let Some(address) = self.address.clone() else {
            return;
        };
        self.run(
            async move {
                config::save_token(&address, None).await?;
                Ok::<_, String>(address)
            },
            |view, done, cx| match done {
                Ok(address) => view.use_service(&address, None, cx),
                Err(why) => view.problem = Some(format!("Couldn't forget the token: {why}")),
            },
            cx,
        );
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
                "Give its address. Browsing needs nothing else; to join projects, add the token its operator gave you.",
            ))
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
