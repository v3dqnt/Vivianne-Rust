//! Shared projects. A token goes in through `run` and never comes back out.

use std::sync::Arc;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::explore::{Action, Command, Explore};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;

#[napi]
#[derive(Debug)]
pub struct NativeExplore {
    explore: Arc<Explore>,
}

impl Default for NativeExplore {
    fn default() -> Self {
        Self::new()
    }
}

#[napi]
impl NativeExplore {
    #[napi(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self {
            explore: Arc::new(Explore::new()),
        }
    }

    #[napi(catch_unwind)]
    pub fn page(&self) -> Result<String> {
        json(&self.explore.page())
    }

    /// The Multiplayer page's people: your projects, friends and requests, as JSON.
    #[napi(catch_unwind)]
    pub fn crowd(&self) -> Result<String> {
        json(&self.explore.crowd())
    }

    /// The People search and the person open from it, as JSON.
    #[napi(catch_unwind)]
    pub fn people(&self) -> Result<String> {
        json(&self.explore.directory())
    }

    /// `command` is a JSON object with a `call`. The promise gives the page once it has been done.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn run(&self, command: String) -> AsyncTask<Job> {
        let explore = self.explore.clone();
        read(move || async move {
            // The message never repeats what was sent: it may hold a token.
            let command: Command = serde_json::from_str(&command)
                .map_err(|_| "That is not something this page does.".to_owned())?;
            explore.run(command).await?;
            Ok(explore.page())
        })
    }

    #[allow(clippy::needless_pass_by_value)]
    /// What to ask before a change, as JSON; `null` when nothing is asked.
    #[napi(catch_unwind)]
    pub fn question(&self, action: String) -> Result<String> {
        let action: Action = serde_json::from_str(&action)
            .map_err(|_| failed("That is not a change.".to_owned()))?;
        json(&self.explore.question(&action))
    }
}
