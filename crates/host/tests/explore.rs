//! Shared projects against the real API with a database in memory, and against a stand-in: no sockets (R7), and
//! nothing that reads the keychain.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures::executor::block_on;
use serde_json::{Value, json};
use vivianne_host::explore::{Action, Draft, Explore, Section, Service};
use vivianne_hub::api::{self, Request as HubRequest};
use vivianne_hub::sqlite::Database;
use vivianne_hub_client::{Client, Request, Transport};
use vivianne_projects::permission::Role;

#[derive(Clone)]
struct InMemory(Arc<Database>);

#[async_trait]
impl Transport for InMemory {
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        let body = request
            .body
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_default();
        // The server answers sign-in itself, before the API; this one has no provider.
        if request.path == "/v1/sign-in" {
            return Ok((
                404,
                json!({ "error": "this service has no sign-in set up" }),
            ));
        }
        let done = api::handle(
            &*self.0,
            1_000,
            HubRequest {
                method: request.method,
                path: &request.path,
                query: &request.query,
                bearer,
                idempotency_key: request.idempotency_key.as_deref(),
                body: body.as_bytes(),
            },
        );
        Ok((done.status, done.body))
    }
}

#[allow(clippy::expect_used)]
fn hub() -> InMemory {
    InMemory(Arc::new(Database::in_memory().expect("opens")))
}

#[allow(clippy::expect_used)]
fn client(hub: &InMemory, user: Option<&str>) -> Service {
    let token = user.map(|u| hub.0.issue_token(&u.into(), 0, 1_000_000).expect("issued"));
    let transport: Arc<dyn Transport> = Arc::new(hub.clone());
    Client::new(transport, token)
}

/// Answers like the service: one public project, and a join request that appears once asked.
#[derive(Default)]
struct StandIn {
    asked: Mutex<Vec<String>>,
    /// The token has run out.
    refusing: bool,
    waiting: Mutex<bool>,
}

fn listing() -> Value {
    json!({ "id": "p1", "slug": "charts", "name": "Chart Maker", "summary": "Draws",
        "visibility": "public", "lifecycle": "active", "join_policy": "approval" })
}

#[async_trait]
impl Transport for StandIn {
    #[allow(clippy::unwrap_used)]
    async fn send(&self, request: &Request, bearer: Option<&str>) -> Result<(u16, Value), String> {
        self.asked.lock().unwrap().push(format!(
            "{} {} {}",
            request.method,
            request.path,
            bearer.is_some()
        ));
        if self.refusing && bearer.is_some() {
            return Ok((401, json!({ "error": "sign in first" })));
        }
        let waiting = *self.waiting.lock().unwrap();
        let own = json!({ "id": "r1", "project": "p1", "note": "", "revision": 1,
            "created_at": 1, "expires_at": 2 });
        let body = match (request.method, request.path.as_str()) {
            ("GET", "/v1/directory") => json!({ "projects": [listing()] }),
            ("GET", "/v1/sign-in") => {
                json!({ "authorize_endpoint": "https://id.test/oauth/authorize",
                "client_id": "c", "scope": "openid profile" })
            }
            ("GET", "/v1/me") => json!({ "user": "ann" }),
            ("GET", "/v1/mine") => json!({ "projects": [], "requests": if waiting {
                json!([{ "request": own, "project": listing() }])
            } else {
                json!([])
            } }),
            ("GET", "/v1/projects/p1") => listing(),
            ("GET", "/v1/projects/p1/me") => {
                json!({ "role": null, "status": null, "request": if waiting { own } else { Value::Null } })
            }
            ("POST", "/v1/projects/p1/join-requests") => {
                *self.waiting.lock().unwrap() = true;
                own
            }
            _ => return Ok((404, json!({ "error": "no such call" }))),
        };
        Ok((200, body))
    }
}

fn stand_in(refusing: bool, token: Option<&str>) -> (Arc<StandIn>, Explore) {
    let stand_in = Arc::new(StandIn {
        refusing,
        ..StandIn::default()
    });
    let transport: Arc<dyn Transport> = stand_in.clone();
    let explore = Explore::with_service(Client::new(transport, token.map(str::to_owned)));
    (stand_in, explore)
}

fn named(name: &str) -> Draft {
    Draft {
        name: name.to_owned(),
        ..Draft::default()
    }
}

#[test]
fn an_owner_makes_publishes_and_approves_and_the_asker_joins() {
    let hub = hub();
    let owner = Explore::with_service(client(&hub, Some("owner")));
    let ann = client(&hub, Some("ann"));
    block_on(owner.refresh());

    // Make a project with only a name.
    owner.new_project();
    assert_eq!(owner.page().form.expect("form").join_policies.len(), 4);
    block_on(owner.submit(named("Chart Maker")));
    let open = owner.page().open.expect("opened");
    assert!(open.chips.iter().any(|c| c.text == "not published"));
    assert!(open.tabs.iter().any(|t| t.section == Section::Settings));
    let publish = open.publish.expect("a draft").button.action;

    assert!(owner.question(&publish).is_some(), "publishing asks first");
    assert!(block_on(owner.act(publish.clone(), false)).is_err());
    block_on(owner.act(publish, true)).expect("published");
    assert_eq!(owner.page().front.listings.len(), 1);

    let id = vivianne_projects::model::ProjectId(open.id);
    block_on(ann.join(&id, "hello", "k")).expect("asked");
    block_on(owner.pick_section(Section::Requests));
    let waiting = owner.page().open.and_then(|o| o.requests).expect("read");
    assert_eq!(waiting[0].note, "hello");
    block_on(owner.act(waiting[0].approve.action.clone(), false)).expect("approved");
    block_on(owner.pick_section(Section::People));
    let page = owner.page();
    assert_eq!(page.problem, None);
    let people = page.open.and_then(|o| o.people).expect("read");
    assert_eq!(people.members.len(), 2);
    let ann = people
        .members
        .iter()
        .find(|m| m.user == "ann")
        .expect("joined");
    let remove = Action::Remove {
        user: "ann".to_owned(),
    };
    assert!(ann.menu.iter().any(|b| b.action == remove));
    assert!(ann.menu.iter().any(|b| b.action
        == Action::GiveRole {
            user: "ann".to_owned(),
            role: Role::Maintainer
        }));
    assert!(owner.question(&remove).expect("asks").title.contains("ann"));
}

#[test]
fn an_owner_links_and_unlinks_a_repository() {
    let hub = hub();
    let owner = Explore::with_service(client(&hub, Some("owner")));
    block_on(owner.refresh());
    owner.new_project();
    block_on(owner.submit(named("Chart Maker")));
    let state = || {
        let page = owner.page();
        (
            page.open.expect("open").repository,
            page.problem,
            page.notice,
        )
    };
    let link = |text: &str| {
        block_on(owner.act(
            Action::LinkRepository {
                text: text.to_owned(),
            },
            false,
        ))
        .expect("tried");
    };

    link("https://evil.test/a/b");
    let (linked, problem, _) = state();
    assert_eq!(linked, None);
    assert_eq!(
        problem.as_deref(),
        Some("a repository is owner/name on github.com, or its address")
    );

    link("https://github.com/acme/charts");
    assert_eq!(
        state(),
        (
            Some("acme/charts".to_owned()),
            None,
            Some("Repository linked.".to_owned())
        )
    );

    block_on(owner.act(Action::UnlinkRepository, false)).expect("tried");
    assert_eq!(
        state(),
        (None, None, Some("Repository unlinked.".to_owned()))
    );
}

#[test]
fn signed_out_you_can_look_but_not_manage() {
    let hub = hub();
    let visitor = Explore::with_service(client(&hub, None));
    block_on(visitor.refresh());
    let page = visitor.page();
    assert_eq!((page.account.user, page.problem), (None, None));
    assert_eq!(
        page.account.sign_in_host, None,
        "this service has no sign-in set up"
    );
}

/// A web site with no service on it: every address is a missing page.
struct NoService;

#[async_trait]
impl Transport for NoService {
    async fn send(&self, _: &Request, _: Option<&str>) -> Result<(u16, Value), String> {
        Ok((404, Value::Null))
    }
}

#[test]
fn an_address_with_no_service_says_so() {
    let transport: Arc<dyn Transport> = Arc::new(NoService);
    let explore = Explore::with_service(Client::new(transport, None));
    block_on(explore.refresh());
    assert_eq!(
        explore.page().problem.as_deref(),
        Some("No shared-projects service answers at this address yet.")
    );
}

#[test]
fn browsing_then_asking_to_join_shows_the_request_waiting() {
    let (stand_in, explore) = stand_in(false, Some("t"));
    block_on(explore.refresh());
    let page = explore.page();
    assert_eq!(page.account.user.as_deref(), Some("ann"));
    assert_eq!(page.front.listings.len(), 1);

    block_on(explore.show(&page.front.listings[0].id));
    assert_eq!(
        explore.page().open.expect("open").membership.join,
        Some("Ask to join")
    );
    block_on(explore.act(
        Action::Join {
            note: String::new(),
        },
        false,
    ))
    .expect("tried");
    let page = explore.page();
    let membership = page.open.expect("open").membership;
    assert_eq!(
        membership.button.expect("withdraw").action,
        Action::Withdraw {
            request: "r1".to_owned()
        }
    );
    assert_eq!(page.front.requests.len(), 1);
    assert_eq!(page.problem, None);
    let calls = stand_in.asked.lock().unwrap().clone();
    assert!(
        calls.contains(&"GET /v1/directory false".to_owned()),
        "browsing sends no token: {calls:?}"
    );
}

#[test]
fn a_token_that_ran_out_leaves_the_page_browsing() {
    let (_, explore) = stand_in(true, Some("old"));
    block_on(explore.refresh());
    let page = explore.page();
    assert_eq!(page.account.user, None);
    assert!(
        page.problem
            .is_some_and(|p| p.contains("no longer accepts"))
    );
    // Opened again, it browses without complaint.
    block_on(explore.open_page());
    let page = explore.page();
    assert_eq!((page.problem, page.front.listings.len()), (None, 1));
}

#[test]
fn signed_out_the_page_offers_the_services_sign_in_and_names_its_host() {
    let (_, explore) = stand_in(false, None);
    block_on(explore.refresh());
    assert_eq!(
        explore.page().account.sign_in_host.as_deref(),
        Some("id.test")
    );
}

#[test]
fn an_address_that_may_not_be_used_is_refused_before_anything_is_saved() {
    let explore = Explore::new();
    block_on(explore.connect("http://hub.example.com", "secret"));
    let page = explore.page();
    assert!(!page.connected);
    assert!(
        page.problem
            .as_deref()
            .is_some_and(|p| p.starts_with("Use https://"))
    );
    assert!(
        !serde_json::to_string(&page)
            .expect("json")
            .contains("secret")
    );
}

#[test]
fn changes_made_while_editing_wait_in_a_draft_until_published() {
    let hub = hub();
    let dir = std::env::temp_dir().join(format!("viv-drafts-{}", std::process::id()));
    let owner = Explore::with_service(client(&hub, Some("owner"))).with_drafts_in(dir.clone());
    block_on(owner.refresh());
    owner.new_project();
    block_on(owner.submit(named("Chart Maker")));
    let videos = |e: &Explore| {
        e.page()
            .open
            .expect("open")
            .showcase
            .expect("page")
            .videos
            .len()
    };
    assert_eq!(videos(&owner), 0);

    owner.start_editing();
    block_on(owner.add_video("https://youtu.be/abc".to_owned(), String::new()));
    owner.edit_project();
    block_on(owner.submit(named("Chart Maker 2")));
    let page = owner.page().open.expect("open");
    assert_eq!(page.name, "Chart Maker 2");
    assert_eq!(page.showcase.expect("page").videos.len(), 1);
    assert_eq!(page.draft.expect("a draft").changes, 2);

    // The service still has the live page: the draft stays here.
    let service = client(&hub, Some("owner"));
    let id = vivianne_projects::model::ProjectId(page.id.clone());
    let live = |s: &Service| {
        let name = block_on(s.project(&id)).expect("read").listing().name;
        (name, block_on(s.page(&id)).expect("page").media.len())
    };
    assert_eq!(live(&service), ("Chart Maker".to_owned(), 0));

    block_on(owner.publish_draft());
    let page = owner.page();
    assert_eq!(page.problem, None);
    assert!(page.open.expect("open").draft.is_none());
    assert_eq!(live(&service), ("Chart Maker 2".to_owned(), 1));
    let _ = std::fs::remove_dir_all(dir);
}
