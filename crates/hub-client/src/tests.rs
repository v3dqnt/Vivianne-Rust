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
            &*self.0,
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
        // Only the publishing check lists a project (R4.4).
        let path = format!("/v1/projects/{id}/publish");
        assert_eq!(self.raw("POST", &path, "", Some(owner), None, b"{}").0, 200);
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
async fn the_owner_sets_and_clears_the_repository() {
    let hub = hub();
    let token = hub.token("owner");
    let id = hub.project(&token, "charts");
    let owner = Client::new(hub.clone(), Some(token));
    let revision = owner
        .project(&id)
        .await
        .expect("seen")
        .revision()
        .expect("a member");
    let linked = owner
        .set_repository(&id, revision, Some("https://github.com/acme/charts"))
        .await
        .expect("linked");
    assert_eq!(linked.repository.as_deref(), Some("acme/charts"));
    let Seen::Record(read) = owner.project(&id).await.expect("seen") else {
        panic!("a member is given the record");
    };
    assert_eq!(read.repository.as_deref(), Some("acme/charts"));
    let cleared = owner.set_repository(&id, linked.revision, None).await;
    assert_eq!(cleared.map(|p| p.repository), Ok(None));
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

struct StandInProvider;

#[async_trait]
impl vivianne_hub::signin::IdentityProvider for StandInProvider {
    async fn settings(
        &self,
    ) -> Result<vivianne_projects::wire::SignInSettings, vivianne_hub::signin::Failed> {
        Ok(vivianne_projects::wire::SignInSettings {
            authorize_endpoint: "https://id.test/oauth/authorize".to_owned(),
            client_id: "client".to_owned(),
            scope: "openid profile".to_owned(),
        })
    }

    async fn identify(
        &self,
        sign_in: &vivianne_projects::wire::SignIn,
    ) -> Result<vivianne_hub::signin::Identity, vivianne_hub::signin::Failed> {
        assert_eq!(sign_in.code, "from-the-browser");
        Ok(vivianne_hub::signin::Identity {
            subject: "user_1".to_owned(),
            name: None,
            username: None,
            avatar: None,
        })
    }
}

/// `cargo test -p vivianne-hub-client a_browser_sign_in -- --ignored`
#[tokio::test]
#[ignore = "opens loopback sockets"]
async fn a_browser_sign_in_over_real_http() {
    let db = Arc::new(Database::in_memory().expect("opens"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bound");
    let address = format!("http://{}", listener.local_addr().expect("address"));
    let sign_ins = Arc::new(vivianne_hub::signin::SignIns::new(Some(Box::new(
        StandInProvider,
    ))));
    tokio::spawn(vivianne_hub::server::serve_with(
        listener,
        db,
        sign_ins,
        std::future::pending(),
    ));
    let client = Client::new(Http::new(&address).expect("loopback"), None);
    let settings = client.sign_in_settings().await.expect("set up");
    let attempt = signin::Attempt::begin(&settings).await.expect("listening");
    let part = |name: &str| {
        let url = reqwest::Url::parse(&attempt.url).expect("url");
        url.query_pairs()
            .find(|(k, _)| k == name)
            .expect("there")
            .1
            .into_owned()
    };
    let back = format!(
        "{}?code=from-the-browser&state={}",
        part("redirect_uri"),
        part("state")
    );
    let browser =
        tokio::spawn(async move { reqwest::get(back).await.expect("reached").text().await });
    let done = attempt.finish(&client).await.expect("signed in");
    assert_eq!(done.user, "user_1");
    assert!(
        browser
            .await
            .expect("ran")
            .expect("page")
            .contains("Signed in")
    );
    let http = Http::new(&address).expect("loopback");
    assert_eq!(
        Client::new(http, Some(done.token))
            .me()
            .await
            .expect("me")
            .user,
        "user_1"
    );
}

#[tokio::test]
async fn an_owner_runs_a_project_from_making_it_to_handing_it_on() {
    use vivianne_projects::membership::Status;
    use vivianne_projects::model::{Lifecycle, Visibility};
    use vivianne_projects::wire::{Create, EditListing};

    let hub = hub();
    let (owner, ann) = (
        Client::new(hub.clone(), Some(hub.token("owner"))),
        Client::new(hub.clone(), Some(hub.token("ann"))),
    );
    let new = Create {
        slug: "tools".to_owned(),
        name: "Tools".to_owned(),
        summary: String::new(),
        visibility: Visibility::Public,
        join_policy: vivianne_projects::model::JoinPolicy::Approval,
        about: vivianne_projects::About::default(),
    };
    let made = owner.create(&new, "make-1").await.expect("made");
    assert_eq!(
        owner.create(&new, "make-1").await.expect("same").id,
        made.id
    );
    let id = made.id.clone();
    owner
        .publish(&id, &PublishRequest::default())
        .await
        .expect("listed");
    let read = owner.project(&id).await.expect("read");
    let edit = EditListing {
        revision: read.revision().expect("a member reads the revision"),
        name: "Tools, renamed".to_owned(),
        summary: "Now with a summary".to_owned(),
        about: vivianne_projects::About::default(),
    };
    owner.edit_listing(&id, &edit).await.expect("edited");
    assert!(
        matches!(
            owner.edit_listing(&id, &edit).await,
            Err(Error::Conflict(_))
        ),
        "an old revision"
    );

    let asked = ann.join(&id, "hi", "ask-1").await.expect("asked");
    let waiting = owner.waiting(&id).await.expect("waiting").requests;
    assert_eq!(waiting.len(), 1);
    owner
        .decide(&asked.id, waiting[0].revision, Some(Role::Admin))
        .await
        .expect("approved");
    owner
        .set_role(&id, "ann", Role::Maintainer)
        .await
        .expect("role");
    let members = owner.members(&id).await.expect("members").members;
    assert!(
        members
            .iter()
            .any(|m| m.user.0 == "ann" && m.role == Role::Maintainer)
    );
    owner.set_role(&id, "ann", Role::Admin).await.expect("role");

    owner.offer_ownership(&id, "ann").await.expect("offered");
    assert!(ann.standing(&id).await.expect("standing").offered_ownership);
    ann.accept_ownership(&id).await.expect("accepted");
    assert_eq!(
        ann.standing(&id).await.expect("standing").role,
        Some(Role::Owner)
    );
    owner
        .set_status(&id, "owner", Status::Removed, false)
        .await
        .expect("left");
    assert_eq!(owner.standing(&id).await.map(|s| s.role), Ok(None));
    assert!(!ann.audit(&id).await.expect("audit").events.is_empty());
    ann.set_visibility(&id, Visibility::Private)
        .await
        .expect("hidden");
    ann.set_lifecycle(&id, Lifecycle::Archived)
        .await
        .expect("archived");
}

/// Calls the service the way a host does (`answer`), so routes that are not in `api::handle` are reached too.
#[derive(Clone)]
struct ThroughAnswer {
    db: Arc<Database>,
    sign_ins: Arc<vivianne_hub::signin::SignIns>,
    /// The service's clock, which the test moves.
    now: Arc<std::sync::atomic::AtomicU64>,
}

#[async_trait]
impl Transport for ThroughAnswer {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        let done = vivianne_hub::answer::answer(
            Arc::clone(&self.db),
            &self.sign_ins,
            self.now.load(std::sync::atomic::Ordering::SeqCst),
            vivianne_hub::answer::Incoming {
                method: request.method.to_owned(),
                path: request.path.clone(),
                query: request.query.clone(),
                authorization: bearer.map(|t| format!("Bearer {t}")),
                idempotency_key: request.idempotency_key.clone(),
                content_type: Some("application/json".to_owned()),
                client: Some("127.0.0.1".to_owned()),
                body: request
                    .body
                    .as_ref()
                    .map(|b| b.to_string().into_bytes())
                    .unwrap_or_default(),
            },
        )
        .await;
        Ok((done.status, done.body))
    }
}

fn with_channel(on: bool) -> (ThroughAnswer, String) {
    let db = Arc::new(Database::in_memory().expect("opens"));
    let mut sign_ins = vivianne_hub::signin::SignIns::new(None);
    if on {
        let (private, _) = vivianne_hub::realtime::generate("k").expect("a key");
        sign_ins = sign_ins
            .with_realtime(vivianne_hub::realtime::Minter::from_jwk(&private).expect("reads"));
    }
    let token = db
        .issue_token(&"user_2abc".into(), 0, 10_000_000)
        .expect("issued");
    (
        ThroughAnswer {
            db,
            sign_ins: Arc::new(sign_ins),
            now: Arc::new(std::sync::atomic::AtomicU64::new(NOW)),
        },
        token,
    )
}

#[tokio::test]
async fn the_channel_token_is_asked_once_and_again_only_when_nearly_over() {
    use std::sync::atomic::Ordering::SeqCst;
    let (transport, token) = with_channel(true);
    // One clock for the service and the supply, so a token asked for later is a different one.
    let clock = Arc::clone(&transport.now);
    let tick = Arc::clone(&clock);
    let supply = realtime::RealtimeTokens::with_clock(
        Client::new(transport, Some(token)),
        Arc::new(move || tick.load(SeqCst)),
    );
    let (first, ends) = supply.token().await.expect("a token");
    assert_eq!(first.split('.').count(), 3);
    assert_eq!(ends, (NOW / 1000 + 15 * 60) * 1000);
    // Well inside its life: the one it holds, not a new call.
    clock.store(NOW + 5 * 60_000, SeqCst);
    assert_eq!(supply.token().await.expect("held").0, first);
    // Under a minute left: a new one, good for another fifteen minutes from now.
    let late = NOW + 15 * 60_000 - 30_000;
    clock.store(late, SeqCst);
    let (second, ends) = supply.token().await.expect("renewed");
    assert_ne!(second, first);
    assert_eq!(ends, (late / 1000 + 15 * 60) * 1000);
}

#[tokio::test]
async fn the_channel_token_needs_a_sign_in_and_a_channel() {
    let (transport, _) = with_channel(true);
    let signed_out = Client::new(transport.clone(), None);
    assert_eq!(
        signed_out.realtime_token().await.unwrap_err(),
        Error::SignedOut
    );
    let (off, token) = with_channel(false);
    let off = Client::new(off, Some(token));
    assert_eq!(off.realtime_token().await.unwrap_err(), Error::NotFound);
    // A token the service never issued.
    let stranger = Client::new(transport, Some("vivs_nope".to_owned()));
    assert_eq!(
        stranger.realtime_token().await.unwrap_err(),
        Error::SignedOut
    );
}
