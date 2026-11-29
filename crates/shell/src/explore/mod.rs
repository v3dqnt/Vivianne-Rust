//! Explore shared projects: the public directory with search and categories, a project's page, asking to join, and
//! your own memberships, invitations and requests. The calls are `vivianne_hub_client`'s; the service decides who
//! may do what.
//!
//! "Project" here is a shared project on the service, not the folder the app works in. Its text is written by
//! strangers: it is drawn as plain text, with no links or pictures, and is never put in front of a model.

mod connect;
mod detail;

use std::future::Future;
use std::sync::Arc;

use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{IconName, Selectable as _, Sizable as _};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, SharedString, Subscription, Window, div, px};
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::about::CATEGORIES;
use vivianne_projects::model::ProjectId;
use vivianne_projects::wire::{Listing, Mine, Seen, Standing};

use crate::theme::{self, color};

/// What the service returns in one page of the directory.
const PAGE: usize = 50;

pub type Service = Client<Arc<dyn Transport>>;

/// A project opened from the list.
pub struct Open {
    pub listing: Listing,
    /// Unknown while signed out or loading.
    pub standing: Option<Standing>,
    /// One key per press of "ask to join", kept until it succeeds so a retry asks once.
    pub key: Option<String>,
}

pub struct ExploreView {
    service: Option<Service>,
    /// The saved address, and who the token belongs to there.
    address: Option<String>,
    user: Option<String>,
    listings: Vec<Listing>,
    more: bool,
    mine: Mine,
    category: &'static str,
    open: Option<Open>,
    /// The connection form is showing.
    connecting: bool,
    loading: bool,
    problem: Option<String>,
    /// Which search the list answers, so a slow old one does not overwrite a newer one.
    asked: u64,
    search: Entity<InputState>,
    note: Entity<InputState>,
    address_input: Entity<InputState>,
    token_input: Entity<InputState>,
    /// Calls run on the app's async runtime; a test's stand-in service needs none.
    on_runtime: bool,
    _search: Subscription,
}

fn line(
    placeholder: &'static str,
    window: &mut Window,
    cx: &mut Context<ExploreView>,
) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

impl ExploreView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::build(None, true, window, cx)
    }

    fn build(
        service: Option<Service>,
        on_runtime: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = line("Search shared projects", window, cx);
        let entered = cx.subscribe(&search, |view, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                view.search_again(cx);
            }
        });
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Your token")
                .masked(true)
        });
        Self {
            service,
            address: None,
            user: None,
            listings: Vec::new(),
            more: false,
            mine: Mine::default(),
            category: "",
            open: None,
            connecting: false,
            loading: false,
            problem: None,
            asked: 0,
            search,
            note: line("Say something about yourself (optional)", window, cx),
            address_input: line("https://hub.example.com", window, cx),
            token_input,
            on_runtime,
            _search: entered,
        }
    }

    /// Runs `work` off the UI thread and gives its answer to `done`.
    fn run<T: Send + 'static>(
        &mut self,
        work: impl Future<Output = T> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let answer = if self.on_runtime {
            match crate::backend::spawn(work) {
                Some(receiver) => cx
                    .background_executor()
                    .spawn(async move { receiver.await.ok() }),
                None => {
                    self.problem = Some("The app's services didn't start.".to_owned());
                    return;
                }
            }
        } else {
            cx.background_executor()
                .spawn(async move { Some(work.await) })
        };
        cx.spawn(async move |this, cx| {
            if let Some(answer) = answer.await {
                this.update(cx, |view, cx| {
                    done(view, answer, cx);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        cx.notify();
    }

    /// Says what went wrong. A token the service no longer accepts means signed out.
    fn failed(&mut self, error: &Error) {
        if *error == Error::SignedOut {
            self.user = None;
        }
        self.problem = Some(error.to_string());
    }

    /// Reads the list again and, when signed in, what is mine.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.service.is_some() {
            self.problem = None;
            self.search_again(cx);
            self.load_mine(cx);
        }
    }

    fn search_again(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        self.load_page(None, cx);
    }

    fn load_page(&mut self, after: Option<String>, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.asked += 1;
        let asked = self.asked;
        let text = self.search.read(cx).value().to_string();
        let category = self.category;
        self.loading = true;
        let first = after.is_none();
        self.run(
            async move { service.directory(&text, category, after.as_deref()).await },
            move |view, found, _| {
                if view.asked != asked {
                    return;
                }
                view.loading = false;
                match found {
                    Ok(found) => {
                        view.more = found.projects.len() >= PAGE;
                        if first {
                            view.listings = found.projects;
                        } else {
                            view.listings.extend(found.projects);
                        }
                    }
                    Err(error) => view.failed(&error),
                }
            },
            cx,
        );
    }

    fn load_mine(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone().filter(Service::signed_in) else {
            self.mine = Mine::default();
            self.user = None;
            return;
        };
        self.run(
            async move {
                let me = service.me().await?;
                Ok::<_, Error>((me, service.mine().await?))
            },
            |view, found, _| match found {
                Ok((me, mine)) => {
                    view.user = Some(me.user);
                    view.mine = mine;
                }
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    /// Opens a project's page.
    fn show(&mut self, listing: Listing, cx: &mut Context<Self>) {
        let id = listing.id.clone();
        self.problem = None;
        self.open = Some(Open {
            listing,
            standing: None,
            key: None,
        });
        self.load_standing(id, cx);
        cx.notify();
    }

    fn load_standing(&mut self, id: ProjectId, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone().filter(Service::signed_in) else {
            return;
        };
        let asked = id.clone();
        self.run(
            async move {
                let standing = service.standing(&asked).await?;
                let seen = service.project(&asked).await?;
                Ok::<_, Error>((standing, seen))
            },
            move |view, found: Result<(Standing, Seen), Error>, _| {
                // The person may have gone back or opened another.
                let Some(open) = view.open.as_mut().filter(|o| o.listing.id == id) else {
                    return;
                };
                match found {
                    Ok((standing, seen)) => {
                        open.standing = Some(standing);
                        open.listing = seen.listing();
                    }
                    Err(error) => view.failed(&error),
                }
            },
            cx,
        );
    }

    /// After a change: the page and what is mine are read again.
    fn changed(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.open.as_ref().map(|o| o.listing.id.clone()) {
            self.load_standing(id, cx);
        }
        self.load_mine(cx);
    }

    fn join(&mut self, cx: &mut Context<Self>) {
        let (Some(service), Some(open)) = (self.service.clone(), self.open.as_mut()) else {
            return;
        };
        let key = open
            .key
            .get_or_insert_with(|| uuid::Uuid::new_v4().to_string())
            .clone();
        let id = open.listing.id.clone();
        let note = self.note.read(cx).value().to_string();
        self.problem = None;
        self.run(
            async move { service.join(&id, &note, &key).await },
            |view, asked, cx| match asked {
                Ok(_) => {
                    if let Some(open) = view.open.as_mut() {
                        open.key = None;
                    }
                    view.changed(cx);
                }
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    fn withdraw(&mut self, request: String, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.problem = None;
        self.run(
            async move { service.withdraw(&request).await },
            |view, done, cx| match done {
                Ok(_) => view.changed(cx),
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    fn accept(&mut self, id: ProjectId, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone() else {
            return;
        };
        self.problem = None;
        self.run(
            async move { service.accept_invite(&id).await },
            |view, done, cx| match done {
                Ok(()) => view.changed(cx),
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let who = match (&self.address, &self.user) {
            (Some(address), Some(user)) => format!("{user} at {address}"),
            (Some(address), None) => format!("browsing {address}, not signed in"),
            (None, _) => "not connected".to_owned(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(20.0))
                    .text_color(color(theme::TEXT))
                    .child("Explore shared projects"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(color(theme::FAINT))
                    .child(who),
            )
            .child(
                Button::new("explore-refresh")
                    .ghost()
                    .small()
                    .label("Refresh")
                    .on_click(cx.listener(|view, _, _, cx| view.refresh(cx))),
            )
            .child(
                Button::new("explore-connection")
                    .ghost()
                    .small()
                    .label("Connection")
                    .selected(self.connecting)
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.connecting = !view.connecting;
                        cx.notify();
                    })),
            )
    }

    /// Your memberships, invitations and requests waiting.
    fn yours(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if self.mine.projects.is_empty() && self.mine.requests.is_empty() {
            return None;
        }
        let memberships = self.mine.projects.iter().enumerate().map(|(index, entry)| {
            let listing = entry.project.clone();
            let id = listing.id.clone();
            let invited = entry.status == vivianne_projects::membership::Status::Invited;
            let what = format!("{:?}, {:?}", entry.role, entry.status).to_lowercase();
            row(("mine", index))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(entry.project.name.clone()),
                )
                .child(div().text_color(color(theme::MUTED)).child(what))
                .when(invited, |row| {
                    row.child(
                        Button::new(("accept", index))
                            .outline()
                            .xsmall()
                            .label("Accept invitation")
                            .on_click(
                                cx.listener(move |view, _, _, cx| view.accept(id.clone(), cx)),
                            ),
                    )
                })
                .on_click(cx.listener(move |view, _, _, cx| view.show(listing.clone(), cx)))
        });
        let requests = self.mine.requests.iter().enumerate().map(|(index, asked)| {
            let request = asked.request.id.clone();
            let name = asked.project.as_ref().map_or_else(
                || "A project you can no longer see".to_owned(),
                |p| p.name.clone(),
            );
            row(("asked", index))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(div().text_color(color(theme::MUTED)).child("waiting"))
                .child(
                    Button::new(("withdraw", index))
                        .ghost()
                        .xsmall()
                        .label("Withdraw")
                        .on_click(
                            cx.listener(move |view, _, _, cx| view.withdraw(request.clone(), cx)),
                        ),
                )
        });
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(div().text_color(color(theme::MUTED)).child("Yours"))
                .children(memberships)
                .children(requests),
        )
    }

    fn directory(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let categories =
            std::iter::once("")
                .chain(CATEGORIES)
                .enumerate()
                .map(|(index, category)| {
                    Button::new(("category", index))
                        .ghost()
                        .xsmall()
                        .label(if category.is_empty() { "all" } else { category })
                        .selected(self.category == category)
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.category = category;
                            view.search_again(cx);
                        }))
                });
        let listings = self.listings.iter().enumerate().map(|(index, listing)| {
            let open = listing.clone();
            let tags = listing.about.tags.join(", ");
            let facts: Vec<&str> = [listing.about.category.as_str(), tags.as_str()]
                .into_iter()
                .filter(|f| !f.is_empty())
                .collect();
            div()
                .id(("listing", index))
                .flex()
                .flex_col()
                .gap(px(2.0))
                .px(px(12.0))
                .py(px(9.0))
                .rounded(px(10.0))
                .bg(color(theme::SURFACE))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(color(theme::TEXT))
                                .child(listing.name.clone()),
                        )
                        .child(
                            div()
                                .text_color(color(theme::FAINT))
                                .child(listing.slug.clone()),
                        ),
                )
                .child(
                    div()
                        .truncate()
                        .text_color(color(theme::MUTED))
                        .child(listing.summary.clone()),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_XS))
                        .text_color(color(theme::FAINT))
                        .child(facts.join(" · ")),
                )
                .on_click(cx.listener(move |view, _, _, cx| view.show(open.clone(), cx)))
        });
        let empty = if self.loading {
            Some("Loading…")
        } else if self.listings.is_empty() && self.problem.is_none() {
            Some("No public projects match.")
        } else {
            None
        };
        let last = self.listings.last().map(|l| l.slug.clone());
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                Input::new(&self.search).cleanable(true).suffix(
                    Button::new("explore-search")
                        .ghost()
                        .xsmall()
                        .icon(IconName::Search)
                        .on_click(cx.listener(|view, _, _, cx| view.search_again(cx))),
                ),
            )
            .child(div().flex().flex_wrap().gap(px(4.0)).children(categories))
            .children(empty.map(|text| div().text_color(color(theme::MUTED)).child(text)))
            .children(listings)
            .children(last.filter(|_| self.more).map(|after| {
                Button::new("explore-more")
                    .outline()
                    .small()
                    .label("Show more")
                    .on_click(
                        cx.listener(move |view, _, _, cx| view.load_page(Some(after.clone()), cx)),
                    )
            }))
    }
}

fn row(id: (&'static str, usize)) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(SharedString::from(format!("{}-{}", id.0, id.1)))
        .flex()
        .items_center()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(6.0))
        .rounded(px(10.0))
        .bg(color(theme::SURFACE))
}

impl Render for ExploreView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let unconnected = self.service.is_none();
        let body = div()
            .w_full()
            .max_w(px(theme::COLUMN_MAX))
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(self.header(cx))
            .children(
                self.problem
                    .clone()
                    .map(|why| div().text_color(color(theme::DANGER)).child(why)),
            )
            .when(self.connecting || unconnected, |body| {
                body.child(self.connection_form(cx))
            })
            .when(!unconnected, |body| match &self.open {
                Some(open) => body.child(self.project_page(open, cx)),
                None => body.children(self.yours(cx)).child(self.directory(cx)),
            });
        div()
            .id("explore")
            .size_full()
            .overflow_y_scroll()
            .flex()
            .justify_center()
            .px(px(theme::SIDE_PAD))
            .py(px(theme::GAP))
            .text_size(px(theme::TEXT_SM))
            .child(body)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
