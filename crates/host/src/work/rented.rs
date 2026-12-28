//! A cloud machine the service rented for one person (`cloud/hub/src/cloud.rs`): what it is given when it starts. It
//! gets no sign-in, only a token for the jobs it takes, and that is kept in memory.

use std::collections::BTreeMap;

use serde::Deserialize;
use vivianne_hub_client::{Client, Http, config};

use super::{secrets, state::Switch};

#[derive(Deserialize)]
struct Given {
    worker: String,
    token: String,
    #[serde(default)]
    address: Option<String>,
    keys: BTreeMap<String, String>,
}

/// Makes this machine what `text` says, and gives what it calls the service with.
///
/// # Errors
/// That is not what the service gives a machine, or it could not be written.
pub async fn settle(text: &str) -> Result<Client<Http>, String> {
    // Its text is not in the error: it holds the keys.
    let given: Given = serde_json::from_str(text)
        .map_err(|_| "That is not what the service gives a machine it rented.")?;
    let address = given.address.as_deref().unwrap_or(config::DEFAULT_ADDRESS);
    let transport = Http::new(&config::check_address(address)?)?;
    // Never to a file: the commands of a job can read every one.
    vivianne_ai::held_keys::switch_on();
    Switch {
        id: given.worker,
        ..Switch::default()
    }
    .save()?;
    for (provider, key) in &given.keys {
        secrets::keep_key(provider, Some(key)).await?;
    }
    Ok(Client::new(transport, Some(given.token)))
}
