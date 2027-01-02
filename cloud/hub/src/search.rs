//! Searching the web for whoever is signed in, through Tavily with this service's key: `POST /v1/search`. What was
//! searched for is not written down here, only how often.

use std::sync::Arc;
use std::time::Duration;

use reqwest::Method;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::answer::Incoming;
use crate::api::{Response, failure};
use crate::backend::Backend;
use crate::outside::Outside;
use crate::page_answer::blocking;
use crate::signin::SignIns;
use crate::uses::{Most, take};

const ADDRESS: &str = "https://api.tavily.com";
/// Each search is one of Tavily's credits.
const A_DAY: Most = Most {
    each: 200,
    all: 2_000,
};
/// Somebody may be waiting for it on a call.
const PATIENCE: Duration = Duration::from_secs(12);
const MOST_WANT: usize = 400;
const MOST_RESULTS: usize = 5;
const MOST_TEXT: usize = 1_500;

pub struct Search(Outside);

impl std::fmt::Debug for Search {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Search")
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    want: String,
    /// What happened lately, from the press.
    #[serde(default)]
    news: bool,
}

fn asked(body: &[u8]) -> Result<Asked, Response> {
    let asked: Asked = serde_json::from_slice(body)
        .map_err(|_| failure(400, "the request body is not what this call takes"))?;
    if asked.want.trim().is_empty() || asked.want.chars().count() > MOST_WANT {
        return Err(failure(400, "a search is 1 to 400 characters"));
    }
    Ok(asked)
}

fn away() -> Response {
    failure(502, "the web could not be searched now")
}

impl Search {
    /// `address` is for a stand-in on this machine.
    ///
    /// # Errors
    /// The key is not one that can be sent.
    pub fn new(address: Option<&str>, key: &str) -> Result<Self, String> {
        let key = format!("Bearer {}", key.trim());
        Outside::new(address.unwrap_or(ADDRESS), "authorization", &key).map(Self)
    }

    async fn find(&self, asked: &Asked) -> Result<Value, Response> {
        let body = json!({
            "query": asked.want.trim(), "topic": if asked.news { "news" } else { "general" },
            "search_depth": "fast", "chunks_per_source": 2, "max_results": MOST_RESULTS,
            "include_published_date": true,
        });
        let going = self.0.ask(Method::POST, "/search", &[], Some(&body));
        let (status, said) = tokio::time::timeout(PATIENCE, going)
            .await
            .map_err(|_| away())?
            .map_err(|_| away())?;
        match status {
            200 => {}
            401 | 403 => {
                eprintln!("viv-hub: Tavily refused the key ({status})");
                return Err(failure(503, "this service's web search does not work now"));
            }
            429 | 432 | 433 => {
                eprintln!("viv-hub: Tavily's limit is reached ({status})");
                return Err(failure(429, "web search is used up for now"));
            }
            400 | 422 => return Err(failure(400, "that cannot be searched for")),
            _ => return Err(away()),
        }
        let results: Vec<Value> = said["results"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|r| {
                r["url"]
                    .as_str()
                    .is_some_and(|u| u.starts_with("https://") || u.starts_with("http://"))
            })
            .take(MOST_RESULTS)
            .map(|r| {
                let text = r["content"].as_str().unwrap_or_default();
                let text: String = text.chars().take(MOST_TEXT).collect();
                json!({ "title": r["title"], "url": r["url"], "text": text, "date": r["published_date"] })
            })
            .collect();
        Ok(json!({ "results": results }))
    }
}

pub(crate) async fn answer<B: Backend + 'static>(
    db: &Arc<B>,
    sign_ins: &SignIns,
    now: u64,
    request: &Incoming,
) -> Option<Response> {
    if (request.method.as_str(), request.path.as_str()) != ("POST", "/v1/search") {
        return None;
    }
    let done = async {
        let search = sign_ins.search();
        let wanted = asked(&request.body);
        let counts = search.is_some() && wanted.is_ok();
        blocking(db, now, request, move |projects, call| {
            if counts {
                take(projects.store, &call.user, call.now, "search", 1, A_DAY)?;
            }
            Ok(())
        })
        .await?;
        let search = search.ok_or_else(|| failure(503, "this service has no web search yet"))?;
        search.find(&wanted?).await
    };
    Some(match done.await {
        Ok(body) => Response { status: 200, body },
        Err(refusal) => refusal,
    })
}
