//! Which service is used, and signing in to it. The token is kept in the system keychain and never leaves this
//! module for an interface.

use std::sync::Arc;

use futures::channel::oneshot;
use vivianne_hub_client::signin::Attempt;
use vivianne_hub_client::{Client, Error, Http, Transport, avatar, config};
use vivianne_projects::wire::Listing;

use super::{Explore, Service};
use crate::saved::profile;

/// Fills a blank profile from what the account signed in with: its name (or handle) and picture. Best-effort: a
/// picture that cannot be fetched, or a profile that cannot be saved, never fails the sign-in. Nothing the person
/// set themselves is replaced (`profile::adopt`).
async fn adopt_profile(name: Option<String>, picture_address: Option<String>) {
    let picture = match picture_address.filter(|_| profile::lacks_photo()) {
        Some(address) => avatar::fetch(&address).await.ok(),
        None => None,
    };
    let _ = tokio::task::spawn_blocking(move || {
        profile::adopt(
            name.as_deref(),
            picture
                .as_ref()
                .map(|(bytes, ext)| (bytes.as_slice(), *ext)),
        )
    })
    .await;
}

/// A sign-in under way.
pub(super) struct Waiting {
    /// The page to open in the browser.
    pub url: String,
    /// Taken by whoever waits for the answer.
    attempt: Option<(Attempt, oneshot::Receiver<()>)>,
    /// Dropping it stops the waiting.
    _stop: oneshot::Sender<()>,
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

impl Explore {
    /// Reads your memberships, only if you have signed in before: nothing is sent otherwise.
    pub async fn connect_if_signed_in(&self) {
        if self.service().is_some() {
            return;
        }
        if let Ok(Some(ready)) = prepare().await
            && ready.token.is_some()
        {
            self.use_service(&ready.address, ready.token).await;
        }
    }

    /// Connects, then reads the lists. Called each time the page is opened.
    pub async fn open_page(&self) {
        if self.service().is_some() {
            self.refresh().await;
            return;
        }
        match prepare().await {
            Ok(Some(ready)) => self.use_service(&ready.address, ready.token).await,
            // Nothing set up: ask for the address instead of waiting.
            Ok(None) => self.state().connecting = true,
            Err(why) => {
                self.state().problem = Some(format!("Couldn't open shared projects: {why}"))
            }
        }
    }

    /// The page, at one project when given, otherwise at the directory.
    pub async fn go_to(&self, listing: Option<Listing>) {
        self.back();
        self.open_page().await;
        if let Some(listing) = listing {
            self.show_listing(listing).await;
        }
    }

    async fn use_service(&self, address: &str, token: Option<String>) {
        let made = Http::new(address).map(|http| {
            let http: Arc<dyn Transport> = Arc::new(http);
            Client::new(http, token)
        });
        match made {
            Ok(made) => {
                self.replace(made, address);
                self.refresh().await;
            }
            Err(why) => self.state().problem = Some(why),
        }
    }

    fn replace(&self, service: Service, address: &str) {
        let mut state = self.state();
        state.service = Some(service);
        state.generation += 1;
        state.leave_rooms();
        state.address = Some(address.to_owned());
        state.user = None;
        state.name = None;
        state.profile_synced = false;
        state.sign_in = None;
        state.waiting = None;
        state.open = None;
        state.form = None;
        state.listings.clear();
        state.connecting = false;
    }

    /// Saves what was typed and connects. An empty address keeps the one in use; an empty token keeps the one saved
    /// for that address.
    pub async fn connect(&self, address: &str, token: &str) {
        let typed = if address.trim().is_empty() {
            self.state().address.clone().unwrap_or_default()
        } else {
            address.to_owned()
        };
        match config::check_address(&typed) {
            Ok(address) => self.save_and_use(address, token.trim().to_owned()).await,
            Err(why) => self.state().problem = Some(why),
        }
    }

    pub async fn use_default(&self) {
        self.save_and_use(config::DEFAULT_ADDRESS.to_owned(), String::new())
            .await;
    }

    async fn save_and_use(&self, address: String, token: String) {
        {
            let mut state = self.state();
            state.clear_messages();
            state.service = None;
            state.generation += 1;
            state.leave_rooms();
        }
        let ready = async {
            config::save_address(&address).await?;
            if !token.is_empty() {
                config::save_token(&address, Some(&token)).await?;
            }
            prepare().await
        }
        .await;
        match ready {
            Ok(Some(ready)) => self.use_service(&ready.address, ready.token).await,
            Ok(None) => self.state().problem = Some("That address wasn't saved.".to_owned()),
            Err(why) => self.state().problem = Some(format!("Couldn't save the connection: {why}")),
        }
    }

    /// Asks the service how to sign in, while signed out. Not offering it is not a problem.
    pub(super) async fn load_sign_in(&self) {
        let Some((service, generation)) = self.service().filter(|(s, _)| !s.signed_in()) else {
            return;
        };
        let found = service.sign_in_settings().await;
        let mut state = self.state();
        if state.generation != generation {
            return;
        }
        match found {
            Ok(settings) => state.sign_in = Some(settings),
            Err(Error::NotFound) => state.sign_in = None,
            Err(error) => state.problem = Some(format!("Couldn't load sign-in: {error}")),
        }
    }

    /// Listens on this machine for the answer. The page's `waiting` address is then opened in the browser, and
    /// [`Self::finish_sign_in`] waits.
    pub async fn begin_sign_in(&self) {
        let settings = {
            let mut state = self.state();
            if state.service.is_none() || state.address.is_none() || state.waiting.is_some() {
                return;
            }
            state.clear_messages();
            state.sign_in.clone()
        };
        let Some(settings) = settings else {
            return;
        };
        let begun = Attempt::begin(&settings).await;
        let mut state = self.state();
        match begun {
            Ok(attempt) => {
                let (stop, stopped) = oneshot::channel();
                state.waiting = Some(Waiting {
                    url: attempt.url.clone(),
                    attempt: Some((attempt, stopped)),
                    _stop: stop,
                });
            }
            Err(why) => state.problem = Some(why),
        }
    }

    pub fn cancel_sign_in(&self) {
        self.state().waiting = None;
    }

    /// Waits for the browser and keeps the token the service answers with.
    pub async fn finish_sign_in(&self) {
        let taken = {
            let mut state = self.state();
            let attempt = state.waiting.as_mut().and_then(|w| w.attempt.take());
            attempt
                .zip(state.service.clone())
                .zip(state.address.clone())
        };
        let Some((((attempt, stopped), service), address)) = taken else {
            return;
        };
        let signed: Result<Option<Option<String>>, String> = async {
            let finishing = Box::pin(attempt.finish(&service));
            let done = match futures::future::select(finishing, stopped).await {
                futures::future::Either::Left((done, _)) => done?,
                futures::future::Either::Right(_) => return Ok(None),
            };
            config::save_token(&address, Some(&done.token)).await?;
            adopt_profile(done.name.or(done.username), done.avatar).await;
            config::token(&address).await.map(Some)
        }
        .await;
        // The person may have moved to another service meanwhile.
        if self.state().address.as_deref() != Some(address.as_str()) {
            return;
        }
        match signed {
            // Cancelled: nothing to say.
            Ok(None) => {}
            Ok(Some(token)) => {
                self.use_service(&address, token).await;
                self.state().notice = Some("You're signed in.".to_owned());
            }
            Err(why) => {
                let mut state = self.state();
                state.problem = Some(why);
                state.waiting = None;
            }
        }
    }

    pub async fn sign_out(&self) {
        let (service, address) = {
            let state = self.state();
            (state.service.clone(), state.address.clone())
        };
        let Some(address) = address else {
            return;
        };
        let ended = match &service {
            Some(service) => service.sign_out().await,
            None => Ok(()),
        };
        // Forgotten here even when the service can't be told.
        if let Err(why) = config::save_token(&address, None).await {
            self.state().problem = Some(format!("Couldn't sign out: {why}"));
            return;
        }
        // Sync belongs to the account that turned it on: the next one to sign in here chooses for itself.
        if let Err(why) = crate::sync::turn_off() {
            self.state().problem = Some(format!("Couldn't turn sync off: {why}"));
        }
        crate::work::signed_out().await;
        self.use_service(&address, None).await;
        if let Err(error) = ended
            && error != Error::SignedOut
        {
            self.state().problem = Some(format!(
                "Signed out here, but the service wasn't told: {error}"
            ));
        }
    }
}
