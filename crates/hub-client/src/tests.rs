//! The client against the real API with an in-memory database: no sockets (R7).

use std::sync::Arc;

use vivianne_hub::api::{self, Request as HubRequest};
use vivianne_hub::sqlite::Database;
use vivianne_projects::permission::Role;

use super::*;

const NOW: u64 = 1_000;

#[derive(Clone)]
struct InMemory(Arc<Database>);

impl InMemory {
    fn raw(
        &self,
        method: &str,
        path: &str,
        query: &str,
        bearer: Option<&str>,
        key: Option<&str>,
        body: &[u8],
    ) -> (u16, Value) {
        let done = api::handle(
            &self.0,
            NOW,
            HubRequest {
                method,
                path,
                query,
                bearer,
                idempotency_key: key,
                body,
            },
        );
        (done.status, done.body)
    }

    fn token(&self, user: &str) -> String {
        self.0
            .issue_token(&user.into(), 0, 1_000_000)
            .expect("issued")
    }

    /// An active public project owned by `owner`.
    fn project(&self, owner: &str, slug: &str) -> ProjectId {
        let body = json!({ "slug": slug, "name": "Chart Maker", "visibility": "public",
            "about": { "category": "tool", "tags": ["plotting"] } });
        let (status, made) = self.raw(
            "POST",
            "/v1/projects",
            "",
            Some(owner),
            None,
            body.to_string().as_bytes(),
        );
        assert_eq!(status, 200, "{made}");
        let id = made["id"].as_str().expect("id").to_owned();
        let path = format!("/v1/projects/{id}/lifecycle");
        let body = br#"{"lifecycle":"active"}"#;
        assert_eq!(self.raw("PUT", &path, "", Some(owner), None, body).0, 200);
        ProjectId(id)
    }
}

#[async_trait]
impl Transport for InMemory {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        let body = request
            .body
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_default();
        Ok(self.raw(
            request.method,
            &request.path,
            &request.query,
            bearer,
            request.idempotency_key.as_deref(),
            body.as_bytes(),
        ))
    }
}

fn hub() -> InMemory {
    InMemory(Arc::new(Database::in_memory().expect("opens")))
}

#[tokio::test]
async fn browsing_needs_no_sign_in_and_searches_what_is_typed() {
    let hub = hub();
    let owner = hub.token("owner");
    hub.project(&owner, "charts");
    let visitor = Client::new(hub.clone(), None);
    let found = visitor
        .directory("chart maker", "tool", None)
        .await
        .expect("listed");
    assert_eq!(found.projects.len(), 1);
    assert_eq!(found.projects[0].about.tags, ["plotting"]);
    // Characters that would change the query stay part of the search.
    assert!(
        visitor
            .directory("chart&category=game", "", None)
            .await
            .expect("listed")
            .projects
            .is_empty()
    );
    assert!(
        visitor
            .directory("", "", Some("charts"))
            .await
            .expect("listed")
            .projects
            .is_empty()
    );
    assert_eq!(visitor.mine().await.map(|_| ()), Err(Error::SignedOut));
}

#[tokio::test]
async fn asking_to_join_once_however_often_it_is_sent_then_withdrawing() {
    let hub = hub();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "charts");
    let ann = Client::new(hub.clone(), Some(ann));
    assert_eq!(ann.me().await.expect("me").user, "ann");
    assert!(
        matches!(ann.project(&id).await, Ok(Seen::Listing(_))),
        "not a member: the listing only"
    );
    let first = ann.join(&id, "hello", "press-1").await.expect("asked");
    let again = ann.join(&id, "hello", "press-1").await.expect("the same");
    assert_eq!(first.id, again.id);
    let mine = ann.mine().await.expect("mine");
    assert_eq!(mine.requests.len(), 1);
    assert_eq!(
        ann.standing(&id)
            .await
            .expect("standing")
            .request
            .map(|r| r.id),
        Some(first.id.clone())
    );
    ann.withdraw(&first.id).await.expect("withdrawn");
    assert!(ann.mine().await.expect("mine").requests.is_empty());

    let owner = Client::new(hub, Some(owner));
    assert!(
        matches!(owner.project(&id).await, Ok(Seen::Record(_))),
        "a member gets the record"
    );
    assert_eq!(
        owner.standing(&id).await.expect("standing").role,
        Some(Role::Owner)
    );
}

#[tokio::test]
async fn what_goes_wrong_is_told_apart() {
    let hub = hub();
    let owner = hub.token("owner");
    let stranger = Client::new(hub.clone(), Some("not-a-token".to_owned()));
    assert_eq!(stranger.me().await.map(|_| ()), Err(Error::SignedOut));
    let owner = Client::new(hub, Some(owner));
    assert_eq!(
        owner
            .project(&ProjectId("nope".to_owned()))
            .await
            .map(|_| ()),
        Err(Error::NotFound)
    );
    // An id cannot reach another call.
    let sneaky = ProjectId("x/../../me".to_owned());
    assert_eq!(
        owner.project(&sneaky).await.map(|_| ()),
        Err(Error::NotFound)
    );
    assert_eq!(segment(".."), "%2E%2E");
}

/// The whole path the app takes: HTTP to the real server on this machine, with a database in memory.
/// `cargo test -p vivianne-hub-client over_real_http -- --ignored`
#[tokio::test]
#[ignore = "opens a loopback socket"]
async fn over_real_http() {
    let db = Arc::new(Database::in_memory().expect("opens"));
    let now = u64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_millis(),
    )
    .expect("fits");
    let owner = db
        .issue_token(&"owner".into(), now, 600_000)
        .expect("issued");
    let ann = db.issue_token(&"ann".into(), now, 600_000).expect("issued");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bound");
    let address = format!("http://{}", listener.local_addr().expect("address"));
    tokio::spawn(vivianne_hub::server::serve(
        listener,
        db,
        std::future::pending(),
    ));
    let http = Http::new(&address).expect("loopback");

    // The two calls that make a project appear, as an operator would send them.
    let made = Request::post(
        "/v1/projects".to_owned(),
        json!({ "slug": "charts", "name": "Chart Maker", "visibility": "public", "about": { "category": "tool" } }),
    );
    let (status, made) = http.send(&made, Some(&owner)).await.expect("sent");
    assert_eq!(status, 200, "{made}");
    let id = ProjectId(made["id"].as_str().expect("id").to_owned());
    let mut active = Request::post(
        format!("/v1/projects/{}/lifecycle", id.0),
        json!({ "lifecycle": "active" }),
    );
    active.method = "PUT";
    assert_eq!(http.send(&active, Some(&owner)).await.expect("sent").0, 200);

    let visitor = Client::new(http.clone(), None);
    let found = visitor
        .directory("chart maker", "tool", None)
        .await
        .expect("listed");
    assert_eq!(found.projects.len(), 1, "a search with a space");
    let ann = Client::new(http.clone(), Some(ann));
    let asked = ann.join(&id, "hello", "key-1").await.expect("asked");
    assert_eq!(ann.mine().await.expect("mine").requests.len(), 1);
    ann.withdraw(&asked.id).await.expect("withdrawn");
    let wrong = Client::new(http, Some("not-a-token".to_owned()));
    assert_eq!(wrong.me().await.map(|_| ()), Err(Error::SignedOut));
}
