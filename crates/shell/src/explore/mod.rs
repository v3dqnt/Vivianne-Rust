//! Explore shared projects: the public directory with search and categories, a project's page, asking to join, and
//! your own memberships, invitations and requests. The calls are `vivianne_hub_client`'s; the service decides who
//! may do what.
//!
//! "Project" here is a shared project on the service, not the folder the app works in. Its text is written by
//! strangers: it is drawn as plain text, with no links or pictures, and is never put in front of a model.

mod connect;
mod detail;
mod list;

use std::future::Future;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Subscription, Window};
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::model::ProjectId;
use vivianne_projects::wire::{Listing, Mine, Seen, SignInSettings, Standing};

/// What the service returns in one page of the directory.
const PAGE: usize = 50;

pub type Service = Client<Arc<dyn Transport>>;

/// Where calls run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Runner {
    /// The app's async runtime, which real HTTP needs.
    App,
    /// A stand-in service needs none.
    #[cfg(test)]
    Here,
}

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
    /// How to sign in here, when the service offers it.
    sign_in: Option<SignInSettings>,
    /// The sign-in page opened in the browser while its answer is awaited; dropping the sender stops waiting.
    waiting: Option<(String, futures::channel::oneshot::Sender<()>)>,
    /// The connection form is showing.
    connecting: bool,
    /// The search last answered; behind `asked` while one is running.
    answered: u64,
    problem: Option<String>,
    /// Which search the list answers, so a slow old one does not overwrite a newer one.
    asked: u64,
    search: Entity<InputState>,
    note: Entity<InputState>,
    address_input: Entity<InputState>,
    token_input: Entity<InputState>,
    runner: Runner,
    /// The join note belongs to the project it was typed on: emptied at the next draw.
    clear_note: bool,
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
        Self::build(None, Runner::App, window, cx)
    }

    fn build(
        service: Option<Service>,
        runner: Runner,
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
            sign_in: None,
            waiting: None,
            connecting: false,
            answered: 0,
            problem: None,
            asked: 0,
            search,
            note: line("Say something about yourself (optional)", window, cx),
            address_input: line("https://hub.example.com", window, cx),
            token_input,
            runner,
            clear_note: false,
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
        let answer = if self.runner == Runner::App {
            if let Some(receiver) = crate::backend::spawn(work) {
                cx.background_executor()
                    .spawn(async move { receiver.await.ok() })
            } else {
                self.problem = Some("The app's services didn't start.".to_owned());
                return;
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

    /// Says what went wrong. A token the service no longer accepts is put down, so the page goes on browsing
    /// instead of failing on every open.
    fn failed(&mut self, error: &Error) {
        let had_token = self.service.as_ref().is_some_and(Service::signed_in);
        if *error == Error::SignedOut && had_token {
            self.service = self.service.as_ref().map(Service::signed_out);
            self.user = None;
            self.mine = Mine::default();
            self.problem = Some(
                "The service no longer accepts your token. You're browsing; add a new one under Connection."
                    .to_owned(),
            );
            return;
        }
        self.problem = Some(error.to_string());
    }

    /// Reads the list again and, when signed in, what is mine.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.service.is_some() {
            self.problem = None;
            self.search_again(cx);
            self.load_mine(cx);
            self.load_sign_in(cx);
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
        let first = after.is_none();
        self.run(
            async move { service.directory(&text, category, after.as_deref()).await },
            move |view, found, _| {
                if view.asked != asked {
                    return;
                }
                view.answered = asked;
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
        self.clear_note = true;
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
                    view.clear_note = true;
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
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
