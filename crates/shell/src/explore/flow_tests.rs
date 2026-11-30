//! Making and running a project in a test window, against the real API with a database in memory: no sockets (R7).

use std::sync::Arc;

use async_trait::async_trait;
use gpui::TestAppContext;
use serde_json::{Value, json};
use vivianne_hub::api::{self, Request as HubRequest};
use vivianne_hub::sqlite::Database;
use vivianne_hub_client::{Client, Request, Transport};
use vivianne_projects::model::Lifecycle;
use vivianne_projects::permission::Role;

use super::*;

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

fn hub() -> InMemory {
    InMemory(Arc::new(Database::in_memory().expect("opens")))
}

fn client(hub: &InMemory, user: Option<&str>) -> Service {
    let token = user.map(|u| hub.0.issue_token(&u.into(), 0, 1_000_000).expect("issued"));
    let transport: Arc<dyn Transport> = Arc::new(hub.clone());
    Client::new(transport, token)
}

#[gpui::test]
fn an_owner_makes_publishes_and_approves_and_the_asker_joins(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let hub = hub();
    let (owner, ann) = (client(&hub, Some("owner")), client(&hub, Some("ann")));
    let (view, cx) =
        cx.add_window_view(|window, cx| ExploreView::build(Some(owner), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();

    // Make a project with only a name.
    cx.update(|window, cx| {
        view.update(cx, |view, cx| view.new_project(window, cx));
        view.update(cx, |view, cx| {
            let form = view.form.as_ref().expect("form");
            form.type_name("Chart Maker", window, cx);
            view.submit(cx);
        });
    });
    cx.run_until_parked();
    let id = cx.read(|cx| {
        let open = view.read(cx).open.as_ref().expect("opened");
        assert_eq!(
            (open.listing.slug.as_str(), open.listing.lifecycle),
            ("chart-maker", Lifecycle::Draft)
        );
        assert!(
            detail::sections(open)
                .iter()
                .any(|(s, _)| *s == Section::Settings)
        );
        open.listing.id.clone()
    });
    // Publishing is what the confirmation leads to.
    cx.update(|window, cx| view.update(cx, |view, cx| view.publish(window, cx)));
    assert!(cx.has_pending_prompt(), "publishing asks first");
    cx.simulate_prompt_answer("Publish");
    cx.run_until_parked();
    assert_eq!(cx.read(|cx| view.read(cx).listings.len()), 1);

    futures::executor::block_on(ann.join(&id, "hello", "k")).expect("asked");
    cx.update(|_, cx| view.update(cx, |view, cx| view.pick_section(Section::Requests, cx)));
    cx.run_until_parked();
    let request = cx.read(|cx| {
        let waiting = view
            .read(cx)
            .open
            .as_ref()
            .and_then(|o| o.requests.as_ref())
            .expect("read");
        (waiting.requests[0].id.clone(), waiting.requests[0].revision)
    });
    cx.update(|_, cx| {
        view.update(cx, |view, cx| {
            view.decide(request, Some(Role::Contributor), cx);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| view.update(cx, |view, cx| view.pick_section(Section::People, cx)));
    cx.run_until_parked();
    cx.read(|cx| {
        let view = view.read(cx);
        assert_eq!(view.problem, None);
        let members = view
            .open
            .as_ref()
            .and_then(|o| o.members.as_ref())
            .expect("read");
        assert_eq!(members.members.len(), 2);
    });
}

#[gpui::test]
fn signed_out_you_can_look_but_not_manage(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let hub = hub();
    let visitor = client(&hub, None);
    let (view, cx) = cx
        .add_window_view(|window, cx| ExploreView::build(Some(visitor), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    cx.read(|cx| {
        let view = view.read(cx);
        assert_eq!((view.user.clone(), view.problem.clone()), (None, None));
        assert!(view.sign_in.is_none(), "this service has no sign-in set up");
    });
}

/// A web site with no service on it: every address is a missing page.
struct NoService;

#[async_trait]
impl Transport for NoService {
    async fn send(&self, _: &Request, _: Option<&str>) -> Result<(u16, Value), String> {
        Ok((404, Value::Null))
    }
}

#[gpui::test]
fn an_address_with_no_service_says_so(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let transport: Arc<dyn Transport> = Arc::new(NoService);
    let service = Client::new(transport, None);
    let (view, cx) = cx
        .add_window_view(|window, cx| ExploreView::build(Some(service), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| view.read(cx).problem.clone()).as_deref(),
        Some("No shared-projects service answers at this address yet.")
    );
}

#[test]
fn the_sign_in_host_and_a_persons_name_are_shown_plainly() {
    assert_eq!(
        connect::host_of("https://id.test/oauth/authorize"),
        "id.test"
    );
    assert_eq!(
        ui::person("user_2abcdefghijklmnop", Some("Ann")),
        "Ann · …klmnop"
    );
    assert_eq!(ui::person("owner", None), "owner");
}
