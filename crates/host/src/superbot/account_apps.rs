//! The page's Apps tab: the person's apps, as their account has them connected.

use serde::Serialize;
use vivianne_hub_client::Error;

#[derive(Debug, Serialize)]
pub struct BotApps {
    pub problem: Option<String>,
    pub web: Web,
    pub apps: Vec<BotApp>,
}

#[derive(Debug, Serialize)]
pub struct Web {
    pub ready: bool,
    pub why: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct BotApp {
    pub id: String,
    pub name: String,
    pub connected: bool,
    pub account: Option<String>,
}

fn words(error: &Error) -> String {
    match error {
        Error::NotFound => "The service does not have apps yet.".to_owned(),
        Error::SignedOut => "Sign in to use your apps.".to_owned(),
        other => other.to_string(),
    }
}

pub async fn list(query: &str) -> BotApps {
    let found = match crate::sync::client().await {
        Ok(client) => client.apps_list(query).await.map_err(|e| words(&e)),
        Err(why) => Err(why),
    };
    match found {
        Ok(apps) => BotApps {
            problem: None,
            web: Web {
                ready: true,
                why: None,
            },
            apps: apps
                .into_iter()
                .map(|app| BotApp {
                    id: app.slug,
                    name: app.name,
                    connected: app.connected,
                    account: None,
                })
                .collect(),
        },
        Err(why) => BotApps {
            web: Web {
                ready: false,
                why: Some(why.clone()),
            },
            problem: Some(why),
            apps: Vec::new(),
        },
    }
}

/// The page where they sign in to the app. Always an `https` address.
///
/// # Errors
/// The service did not give one.
pub async fn connect(app: &str) -> Result<String, String> {
    let client = crate::sync::client().await?;
    client.apps_link(app).await.map_err(|e| words(&e))
}

/// # Errors
/// The service did not do it.
pub async fn disconnect(app: &str) -> Result<(), String> {
    let client = crate::sync::client().await?;
    client.apps_disconnect(app).await.map_err(|e| words(&e))
}
