//! Linear with a personal API key: the open issues assigned to the person, for the Issues page. The key is kept where
//! other connection secrets are and is sent only to Linear.

use std::time::Duration;

use serde_json::{Value, json};

use super::secrets;

const ENDPOINT: &str = "https://api.linear.app/graphql";
const SAVED: &str = "linear-api-key";
const VIEWER: &str = "query { viewer { name } }";
const ASSIGNED: &str = "query { viewer { assignedIssues(first: 50, filter: { state: { type: { nin: [\"completed\", \"canceled\"] } } }, orderBy: updatedAt) { nodes { identifier title url priorityLabel state { name } } pageInfo { hasNextPage } } } }";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub identifier: String,
    pub title: String,
    pub url: String,
    pub state: String,
    pub priority: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Assigned {
    pub issues: Vec<Issue>,
    /// Linear has more than are listed.
    pub more: bool,
}

/// A personal key goes in the header as it is; `Bearer` is for OAuth tokens only.
fn request(client: &reqwest::Client, key: &str, query: &str) -> reqwest::RequestBuilder {
    client
        .post(ENDPOINT)
        .header("Authorization", key)
        .json(&json!({ "query": query }))
}

/// The `data` of an answer, or what Linear says went wrong.
fn data(mut answer: Value) -> Result<Value, String> {
    if let Some(first) = answer.pointer("/errors/0") {
        let said = first
            .pointer("/extensions/userPresentableMessage")
            .or_else(|| first.get("message"))
            .and_then(Value::as_str);
        return Err(format!("Linear: {}", said.unwrap_or("unknown error")));
    }
    Ok(answer["data"].take())
}

async fn ask(key: &str, query: &str) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|why| why.to_string())?;
    let answer = request(&client, key, query)
        .send()
        .await
        .map_err(|why| format!("Linear could not be reached: {why}"))?;
    data(
        answer
            .json()
            .await
            .map_err(|why| format!("Linear's answer could not be read: {why}"))?,
    )
}

async fn saved(field: &str) -> Option<String> {
    secrets::get(SAVED)
        .await?
        .get(field)?
        .as_str()
        .map(str::to_owned)
}

/// The name on the saved key's account, when a key is saved.
pub async fn account() -> Option<String> {
    saved("name").await
}

/// Asks Linear whose key this is, and keeps it if Linear knows it.
///
/// # Errors
/// Linear refuses the key or cannot be reached, or the key cannot be kept.
pub async fn connect(key: String) -> Result<String, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("Enter a Linear personal API key.".to_owned());
    }
    let found = ask(key, VIEWER).await?;
    let name = found
        .pointer("/viewer/name")
        .and_then(Value::as_str)
        .ok_or("Linear did not say whose key this is.")?
        .to_owned();
    secrets::set(SAVED, &json!({ "key": key, "name": name })).await?;
    Ok(name)
}

pub async fn disconnect() {
    let _ = secrets::delete(SAVED).await;
}

fn rows(data: &Value) -> Assigned {
    let text = |issue: &Value, at: &str| {
        issue
            .pointer(at)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let issues = data
        .pointer("/viewer/assignedIssues/nodes")
        .and_then(Value::as_array)
        .map(|nodes| {
            nodes
                .iter()
                .map(|i| Issue {
                    identifier: text(i, "/identifier"),
                    title: text(i, "/title"),
                    url: text(i, "/url"),
                    state: text(i, "/state/name"),
                    priority: text(i, "/priorityLabel"),
                })
                // Only Linear's own pages are opened.
                .filter(|i| i.url.starts_with("https://linear.app/"))
                .collect()
        })
        .unwrap_or_default();
    Assigned {
        issues,
        more: data
            .pointer("/viewer/assignedIssues/pageInfo/hasNextPage")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

/// The open issues assigned to the person, the one changed last first.
///
/// # Errors
/// No key is saved, or Linear refuses it or cannot be reached.
pub async fn assigned() -> Result<Assigned, String> {
    let key = saved("key").await.ok_or("Linear is not connected.")?;
    Ok(rows(&ask(&key, ASSIGNED).await?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_is_sent_as_it_is_and_only_to_linear() {
        let sent = request(&reqwest::Client::new(), "lin_api_test", VIEWER)
            .build()
            .expect("a request");
        assert_eq!(sent.url().as_str(), ENDPOINT);
        assert_eq!(sent.headers()["Authorization"], "lin_api_test");
    }

    #[test]
    fn issues_are_read_and_an_error_is_said_in_linears_words() {
        let answer = json!({ "data": { "viewer": { "assignedIssues": { "nodes": [
            { "identifier": "A-1", "title": "t", "url": "https://linear.app/x/issue/A-1", "priorityLabel": "High", "state": { "name": "Todo" } },
            { "identifier": "A-2", "title": "u", "url": "https://elsewhere.example/A-2" }
        ], "pageInfo": { "hasNextPage": true } } } } });
        let found = rows(&data(answer).expect("data"));
        assert!(found.more && found.issues.len() == 1 && found.issues[0].state == "Todo");
        let refused = json!({ "errors": [{ "message": "m", "extensions": { "userPresentableMessage": "You need to authenticate." } }] });
        assert_eq!(
            data(refused),
            Err("Linear: You need to authenticate.".to_owned())
        );
    }
}
