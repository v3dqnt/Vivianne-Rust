//! Shared projects: finding them, joining them, making your own and running it. The calls are
//! `vivianne_hub_client`'s; the service decides who may do what, and `vivianne_projects::permission` only decides
//! which controls are worth showing.
//!
//! "Project" here is a shared project on the service, not the folder the app works in. Its text is written by
//! strangers: it is drawn as plain text, with no links or pictures, and is never put in front of a model.

// What every screen stands on is in `ui-base`; the names stay as they were, so `crate::theme` still reads.
pub(crate) use vivianne_ui_base::{backend, confirm, theme};

mod connect;
mod detail;
mod form;
mod list;
mod manage;
mod people;
mod ui;

use std::future::Future;
use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::{Context, Entity, Subscription, Window};
use vivianne_hub_client::{Client, Error, Transport};
use vivianne_projects::model::{Project, ProjectId};
use vivianne_projects::wire::{
    Audit, Listing, Members, Mine, Requests, Seen, SignInSettings, Standing,
};

use self::form::Form;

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

/// The two lists of the front page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    Discover,
    Yours,
}

/// The parts of one project's page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Section {
    Overview,
    Requests,
    People,
    Settings,
    Activity,
}

/// A project opened from a list.
pub struct Open {
    pub listing: Listing,
    /// The whole record, which only an active member is given.
    pub record: Option<Box<Project>>,
    /// Unknown while signed out or loading.
    pub standing: Option<Standing>,
    /// One key per press of "ask to join", kept until it succeeds so a retry asks once.
    pub key: Option<String>,
    pub section: Section,
    pub requests: Option<Requests>,
    pub members: Option<Members>,
    pub audit: Option<Audit>,
}

impl Open {
    fn new(listing: Listing) -> Self {
        Self {
            listing,
            record: None,
            standing: None,
            key: None,
            section: Section::Overview,
            requests: None,
            members: None,
            audit: None,
        }
    }
}

pub struct ExploreView {
    service: Option<Service>,
    address: Option<String>,
    /// The signed-in person's id, and their name where the service has one.
    user: Option<String>,
    name: Option<String>,
    listings: Vec<Listing>,
    more: bool,
    mine: Mine,
    category: &'static str,
    front: Front,
    open: Option<Open>,
    form: Option<Form>,
    /// How to sign in here, when the service offers it.
    sign_in: Option<SignInSettings>,
    /// The sign-in page opened in the browser while its answer is awaited; dropping the sender stops waiting.
    waiting: Option<(String, futures::channel::oneshot::Sender<()>)>,
    /// The panel for using another service is showing.
    connecting: bool,
    /// The search last answered; behind `asked` while one is running.
    answered: u64,
    asked: u64,
    /// What went wrong, and what just worked.
    problem: Option<String>,
    notice: Option<String>,
    search: Entity<InputState>,
    note: Entity<InputState>,
    invite: Entity<InputState>,
    /// The repository to link to the open project.
    repository_input: Entity<InputState>,
    address_input: Entity<InputState>,
    token_input: Entity<InputState>,
    runner: Runner,
    /// The typed note and id belong to the project they were typed on: emptied at the next draw.
    clear_inputs: bool,
    _search: Subscription,
    _repository: Subscription,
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
        let search = line("Search projects", window, cx);
        let entered = cx.subscribe(&search, |view, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                view.search_again(cx);
            }
        });
        let repository_input = line("owner/name", window, cx);
        let linked = cx.subscribe(&repository_input, |view, _, event, cx| {
            if matches!(event, InputEvent::PressEnter { .. }) {
                view.link_repository(cx);
            }
        });
        let token_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Token from the service's operator")
                .masked(true)
        });
        Self {
            service,
            address: None,
            user: None,
            name: None,
            listings: Vec::new(),
            more: false,
            mine: Mine::default(),
            category: "",
            front: Front::Discover,
            open: None,
            form: None,
            sign_in: None,
            waiting: None,
            connecting: false,
            answered: 0,
            asked: 0,
            problem: None,
            notice: None,
            search,
            note: line("Say something about yourself (optional)", window, cx),
            invite: line("Their member id", window, cx),
            repository_input,
            address_input: line("https://hub.example.com", window, cx),
            token_input,
            runner,
            clear_inputs: false,
            _search: entered,
            _repository: linked,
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
        self.notice = None;
        let had_token = self.service.as_ref().is_some_and(Service::signed_in);
        if *error == Error::SignedOut && had_token {
            self.service = self.service.as_ref().map(Service::signed_out);
            self.user = None;
            self.name = None;
            self.mine = Mine::default();
            self.problem = Some(
                "The service no longer accepts your sign-in. You're browsing; sign in again."
                    .to_owned(),
            );
            return;
        }
        self.problem = Some(error.to_string());
    }

    fn clear_messages(&mut self) {
        self.problem = None;
        self.notice = None;
    }

    /// Reads the front page again and, when signed in, what is mine.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.service.is_some() {
            self.clear_messages();
            self.load_page(None, cx);
            self.load_mine(cx);
            self.load_sign_in(cx);
            if let Some(id) = self.open.as_ref().map(|o| o.listing.id.clone()) {
                self.load_project(id, cx);
            }
        }
    }

    fn search_again(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        self.front = Front::Discover;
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
                    // The directory is always there on a real service.
                    Err(Error::NotFound) => {
                        view.problem = Some(
                            "No shared-projects service answers at this address yet.".to_owned(),
                        );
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
            self.name = None;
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
                    view.name = me.name;
                    view.mine = mine;
                }
                Err(error) => view.failed(&error),
            },
            cx,
        );
    }

    /// The projects you belong to, as listed.
    pub fn memberships(&self) -> Vec<Listing> {
        self.mine
            .projects
            .iter()
            .map(|entry| entry.project.clone())
            .collect()
    }

    /// The project whose page is open.
    pub fn viewing(&self) -> Option<ProjectId> {
        self.open.as_ref().map(|open| open.listing.id.clone())
    }

    /// The page, at one project when given, otherwise at the directory.
    pub fn go_to(&mut self, listing: Option<Listing>, cx: &mut Context<Self>) {
        self.back(cx);
        self.open_page(cx);
        if let Some(listing) = listing {
            self.show(listing, cx);
        }
    }

    /// Opens a project's page.
    fn show(&mut self, listing: Listing, cx: &mut Context<Self>) {
        let id = listing.id.clone();
        self.clear_messages();
        self.clear_inputs = true;
        self.form = None;
        self.open = Some(Open::new(listing));
        self.load_project(id, cx);
        cx.notify();
    }

    /// Reads the open project and where you stand with it.
    fn load_project(&mut self, id: ProjectId, cx: &mut Context<Self>) {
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
            move |view, found: Result<(Standing, Seen), Error>, cx| {
                // The person may have gone back or opened another.
                let Some(open) = view.open.as_mut().filter(|o| o.listing.id == id) else {
                    return;
                };
                match found {
                    Ok((standing, seen)) => {
                        open.standing = Some(standing);
                        open.listing = seen.listing();
                        open.record = match seen {
                            Seen::Record(record) => Some(record),
                            Seen::Listing(_) => None,
                        };
                        let section = open.section;
                        view.load_section(section, cx);
                    }
                    Err(error) => view.failed(&error),
                }
            },
            cx,
        );
    }

    /// After a change: the page, the lists and what is mine are read again.
    fn changed(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.open.as_ref().map(|o| o.listing.id.clone()) {
            self.load_project(id, cx);
        }
        self.load_page(None, cx);
        self.load_mine(cx);
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        self.form = None;
        self.clear_messages();
        cx.notify();
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;

#[cfg(test)]
#[path = "flow_tests.rs"]
mod flow_tests;
