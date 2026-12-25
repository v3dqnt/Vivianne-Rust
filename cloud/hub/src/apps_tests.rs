use std::sync::Arc;

use serde_json::{Value, json};

use crate::answer::{Incoming, answer};
use crate::api::Response;
use crate::apps::Apps;
use crate::jobs::{Cell, Cells as _, cells};
use crate::outside::fake::{Asked, Heard, start};
use crate::signin::SignIns;
use crate::sqlite::Database;

const NOW: u64 = 1_000_000;

struct Rig {
    db: Arc<Database>,
    sign_ins: SignIns,
    heard: Heard,
}

/// Composio, with one session per person and rights, and a mail connection each.
fn composio(asked: &Asked) -> (u16, Value) {
    let path = asked.path.as_str();
    if path == "/api/v3.1/tool_router/session" {
        let right = asked.body["tags"].to_string();
        let right = ["readOnly", "destructive"]
            .into_iter()
            .find(|r| right.contains(r));
        let id = format!(
            "{}.{}",
            asked.body["user_id"].as_str().unwrap(),
            right.unwrap_or("all")
        );
        return (200, json!({ "session_id": id }));
    }
    if path.contains("/toolkits") && path.contains("is_connected=true") {
        return (
            200,
            json!({ "items": [
            { "slug": "gmail", "name": "Gmail", "connected_account": { "id": "x" } },
            { "slug": "rare", "name": "Rare", "connected_account": { "id": "y" } },
        ] }),
        );
    }
    if path.contains("/toolkits") {
        return (
            200,
            json!({ "items": [
            { "slug": "slack", "name": "Slack" },
            { "slug": "gmail", "name": "Gmail", "connected_account": { "id": "x" } },
        ] }),
        );
    }
    if path.ends_with("/execute") {
        return match asked.body["tool_slug"].as_str().unwrap() {
            "GMAIL_TRASH" if !path.contains("all") => (
                403,
                json!({ "error": { "code": 4328, "message": "not allowed" } }),
            ),
            "GMAIL_BROKEN" => (
                200,
                json!({ "result_type": "completed", "error": "no such label" }),
            ),
            _ => (
                200,
                json!({ "result_type": "completed", "data": { "in": path } }),
            ),
        };
    }
    if path.ends_with("/link") {
        return (200, json!({ "redirect_url": "https://connect.example/1" }));
    }
    if asked.method == "GET" && path.contains("connected_accounts") {
        // As if it had not looked at whose were asked for.
        let whose = path
            .split("user_ids=")
            .nth(1)
            .unwrap()
            .split('&')
            .next()
            .unwrap();
        return (
            200,
            json!({ "items": [
            { "id": "other", "user_id": "viv-somebody", "toolkit": { "slug": "gmail" } },
            { "id": "mine", "user_id": whose, "toolkit": { "slug": "gmail" } },
            { "id": "drive", "user_id": whose, "toolkit": { "slug": "drive" } },
        ] }),
        );
    }
    (200, json!({}))
}

impl Rig {
    async fn new() -> Self {
        let (address, heard) = start(composio).await;
        Self {
            db: Arc::new(Database::in_memory().expect("opens")),
            sign_ins: SignIns::new(None)
                .with_apps(Apps::new(Some(&address), "k_secret").expect("a key")),
            heard,
        }
    }

    async fn call(&self, user: &str, method: &str, path: &str, body: Value) -> Response {
        let token = self
            .db
            .issue_token(&user.into(), NOW, 1_000)
            .expect("issued");
        let (path, query) = path.split_once('?').unwrap_or((path, ""));
        let asked = Incoming {
            method: method.to_owned(),
            path: path.to_owned(),
            query: query.to_owned(),
            authorization: Some(format!("Bearer {token}")),
            content_type: Some("application/json".to_owned()),
            body: if body.is_null() {
                Vec::new()
            } else {
                body.to_string().into_bytes()
            },
            ..Incoming::default()
        };
        answer(self.db.clone(), &self.sign_ins, NOW, asked).await
    }

    fn paths(&self, holding: &str) -> Vec<String> {
        let heard = self.heard.lock().expect("heard");
        let all = heard.iter().map(|a| format!("{} {}", a.method, a.path));
        all.filter(|p| p.contains(holding)).collect()
    }
}

#[tokio::test]
async fn each_person_has_their_own_and_nobody_names_another() {
    let rig = Rig::new().await;
    let run = json!({ "right": "act", "tool": "GMAIL_SEND_EMAIL", "args": { "to": "x" } });
    let ada = rig.call("ada", "POST", "/v1/apps/run", run.clone()).await;
    let bob = rig.call("bob", "POST", "/v1/apps/run", run.clone()).await;
    assert_eq!((ada.status, bob.status), (200, 200));
    assert_ne!(ada.body, bob.body, "each in a session of their own");
    assert!(!ada.body.to_string().contains("ada"));
    // A session is opened once, and a name that is sent counts for nothing.
    rig.call("ada", "POST", "/v1/apps/run", run).await;
    assert_eq!(
        rig.paths("tool_router/session")
            .iter()
            .filter(|p| p.ends_with("session"))
            .count(),
        2
    );
    let sly = json!({ "right": "act", "tool": "GMAIL_SEND_EMAIL", "args": {}, "user_id": "bob" });
    assert_eq!(
        rig.call("ada", "POST", "/v1/apps/run", sly).await.status,
        400
    );
    for bad in ["../x", "A/B", ""] {
        let run = json!({ "right": "all", "tool": bad });
        assert_eq!(
            rig.call("ada", "POST", "/v1/apps/run", run).await.status,
            400
        );
    }
    let heard = rig.heard.lock().expect("heard");
    assert!(heard.iter().all(|a| a.head.contains("x-api-key: k_secret")));
}

#[tokio::test]
async fn rights_hold_and_what_an_app_says_comes_back() {
    let rig = Rig::new().await;
    let run = |right: &str, tool: &str| json!({ "right": right, "tool": tool, "args": {} });
    let refused = rig
        .call("ada", "POST", "/v1/apps/run", run("look", "GMAIL_TRASH"))
        .await;
    assert_eq!(
        (refused.status, &refused.body["refused"]),
        (200, &json!(true))
    );
    let yes = rig
        .call("ada", "POST", "/v1/apps/run", run("all", "GMAIL_TRASH"))
        .await;
    assert_eq!(yes.body["ok"], true);
    let broken = rig
        .call("ada", "POST", "/v1/apps/run", run("act", "GMAIL_BROKEN"))
        .await;
    assert_eq!(
        broken.body,
        json!({ "ok": false, "refused": false, "text": "no such label" })
    );
    let list = rig
        .call("ada", "GET", "/v1/apps?search=mail%20box", Value::Null)
        .await;
    assert_eq!(
        list.body["apps"][0],
        json!({ "slug": "gmail", "name": "Gmail", "connected": true, "own": true })
    );
    assert_eq!(rig.paths("search=mail%20box").len(), 1);
    assert_eq!(
        rig.call("ada", "GET", "/v1/apps?search=a&user_id=b", Value::Null)
            .await
            .status,
        400
    );
    let link = rig
        .call("ada", "POST", "/v1/apps/link", json!({ "app": "slack" }))
        .await;
    assert_eq!(link.body["url"], "https://connect.example/1");
}

#[tokio::test]
async fn letting_go_of_an_app_never_touches_another_persons() {
    let rig = Rig::new().await;
    assert_eq!(
        rig.call("ada", "DELETE", "/v1/apps/gmail", Value::Null)
            .await
            .status,
        200
    );
    assert_eq!(
        rig.paths("DELETE"),
        ["DELETE /api/v3.1/connected_accounts/mine"]
    );
}

#[tokio::test]
async fn it_needs_a_sign_in_and_a_key_and_a_day_has_an_end() {
    let mut rig = Rig::new().await;
    let nobody = Incoming {
        method: "GET".to_owned(),
        path: "/v1/apps".to_owned(),
        ..Incoming::default()
    };
    assert_eq!(
        answer(rig.db.clone(), &rig.sign_ins, NOW, nobody)
            .await
            .status,
        401
    );
    // Ada's day is nearly over: one more, and then no more, while Bob's goes on.
    let day = NOW / 86_400_000;
    let used = "INSERT INTO hub_use (member, what, day, used) VALUES ($1, $2, $3, $4)";
    rig.db
        .change(used, cells!["ada", "apps", day, 499])
        .expect("written");
    let list = |who: &'static str| rig.call(who, "GET", "/v1/apps", Value::Null);
    assert_eq!(list("ada").await.status, 200);
    let over = list("ada").await;
    assert_eq!(over.status, 429);
    assert!(
        over.body.to_string().contains("tomorrow"),
        "{:?}",
        over.body
    );
    assert_eq!(list("bob").await.status, 200);
    // Everybody's: nobody goes on, and what was refused is not counted as theirs.
    rig.db
        .change(
            "UPDATE hub_use SET used = $1 WHERE member = $2",
            cells![20_000, ""],
        )
        .expect("written");
    assert_eq!(list("bob").await.status, 429);
    let bobs = rig
        .db
        .read("SELECT used FROM hub_use WHERE member = $1", cells!["bob"])
        .expect("read");
    assert_eq!(bobs, [[Cell::from(1)]]);
    rig.sign_ins = SignIns::new(None);
    assert_eq!(
        rig.call("bob", "GET", "/v1/apps", Value::Null).await.status,
        503
    );
}
