//! The person's other apps (`/v1/apps`, which the service keeps with Composio) and the web (`/v1/search`). The service
//! holds both keys.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Client, Error, Request, Transport, encoded, segment};

/// What a call to an app may do. The service holds Composio to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Right {
    /// Only reads.
    Look,
    /// Everything but taking away.
    Act,
    /// What the person said yes to.
    All,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Ran {
    pub ok: bool,
    #[serde(default)]
    pub text: String,
    /// The right it was run with leaves this tool out.
    #[serde(default)]
    pub refused: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct App {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub connected: bool,
    /// There is a connection of the person's to let go of.
    #[serde(default)]
    pub own: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Found {
    #[serde(default)]
    pub title: Option<String>,
    pub url: String,
    pub text: String,
    #[serde(default)]
    pub date: Option<String>,
}

#[derive(Deserialize)]
struct Text {
    text: String,
}
#[derive(Deserialize)]
struct Page {
    url: String,
}
#[derive(Deserialize)]
struct Apps {
    apps: Vec<App>,
}
#[derive(Deserialize)]
struct Results {
    results: Vec<Found>,
}

impl<T: Transport> Client<T> {
    /// Tools of the person's apps for one need, in words for the model.
    ///
    /// # Errors
    /// The service refused or did not answer.
    pub async fn apps_find(&self, want: &str) -> Result<String, Error> {
        let request = Request::post("/v1/apps/find".to_owned(), json!({ "want": want }));
        Ok(self.call::<Text>(request, true).await?.text)
    }

    /// # Errors
    /// As [`Client::apps_find`].
    pub async fn apps_run(&self, right: Right, tool: &str, args: &Value) -> Result<Ran, Error> {
        let body = json!({ "right": right, "tool": tool, "args": args });
        let request = Request::post("/v1/apps/run".to_owned(), body);
        self.call(request, true).await
    }

    /// The https page where the person connects `app`.
    ///
    /// # Errors
    /// As [`Client::apps_find`], or the service gave an address that is not https.
    pub async fn apps_link(&self, app: &str) -> Result<String, Error> {
        let request = Request::post("/v1/apps/link".to_owned(), json!({ "app": app }));
        let url = self.call::<Page>(request, true).await?.url;
        if url.starts_with("https://") {
            Ok(url)
        } else {
            Err(Error::BadReply)
        }
    }

    /// # Errors
    /// As [`Client::apps_find`].
    pub async fn apps_list(&self, search: &str) -> Result<Vec<App>, Error> {
        let mut request = Request::get("/v1/apps".to_owned());
        if !search.trim().is_empty() {
            request.query = format!("search={}", encoded(search.trim()));
        }
        Ok(self.call::<Apps>(request, true).await?.apps)
    }

    /// # Errors
    /// As [`Client::apps_find`].
    pub async fn apps_disconnect(&self, app: &str) -> Result<(), Error> {
        let request = Request::delete(format!("/v1/apps/{}", segment(app)));
        self.call::<Value>(request, true).await.map(drop)
    }

    /// # Errors
    /// As [`Client::apps_find`].
    pub async fn web_search(&self, want: &str, news: bool) -> Result<Vec<Found>, Error> {
        let want: String = want.chars().take(400).collect();
        let body = json!({ "want": want, "news": news });
        let request = Request::post("/v1/search".to_owned(), body);
        Ok(self.call::<Results>(request, true).await?.results)
    }
}
