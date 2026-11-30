//! The page in a test window, against a stand-in service.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use gpui::TestAppContext;
use serde_json::{Value, json};
use vivianne_hub_client::{Client, Request, Transport};

use super::*;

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

#[gpui::test]
fn browsing_then_asking_to_join_shows_the_request_waiting(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let stand_in = Arc::new(StandIn::default());
    let transport: Arc<dyn Transport> = stand_in.clone();
    let service = Client::new(transport, Some("t".to_owned()));
    let (view, cx) = cx
        .add_window_view(|window, cx| ExploreView::build(Some(service), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    let listing = cx.read(|cx| {
        let view = view.read(cx);
        assert_eq!(view.user.as_deref(), Some("ann"));
        assert_eq!(view.listings.len(), 1);
        view.listings[0].clone()
    });

    cx.update(|_, cx| view.update(cx, |view, cx| view.show(listing, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| view.update(cx, ExploreView::join));
    cx.run_until_parked();
    cx.read(|cx| {
        let view = view.read(cx);
        let standing = view
            .open
            .as_ref()
            .and_then(|o| o.standing.as_ref())
            .expect("standing");
        assert_eq!(standing.request.as_ref().map(|r| r.id.as_str()), Some("r1"));
        assert_eq!(view.mine.requests.len(), 1);
        assert_eq!(view.problem, None);
    });
    let calls = stand_in.asked.lock().unwrap().clone();
    assert!(
        calls.contains(&"GET /v1/directory false".to_owned()),
        "browsing sends no token: {calls:?}"
    );
}

#[test]
fn how_to_join_is_said_for_every_policy() {
    use vivianne_projects::model::JoinPolicy;
    for policy in [
        JoinPolicy::Open,
        JoinPolicy::Approval,
        JoinPolicy::InviteOnly,
        JoinPolicy::Closed,
    ] {
        assert!(!detail::joining(policy).is_empty());
    }
}

#[gpui::test]
fn a_token_that_ran_out_leaves_the_page_browsing(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let stand_in: Arc<dyn Transport> = Arc::new(StandIn {
        refusing: true,
        ..StandIn::default()
    });
    let service = Client::new(stand_in, Some("old".to_owned()));
    let (view, cx) = cx
        .add_window_view(|window, cx| ExploreView::build(Some(service), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    cx.read(|cx| {
        let view = view.read(cx);
        assert!(!view.service.as_ref().expect("kept").signed_in());
        assert!(
            view.problem
                .as_deref()
                .is_some_and(|p| p.contains("no longer accepts"))
        );
    });
    // Opened again, it browses without complaint.
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    cx.read(|cx| {
        let view = view.read(cx);
        assert_eq!((view.problem.clone(), view.listings.len()), (None, 1));
    });
}

#[gpui::test]
fn a_note_typed_for_one_project_is_not_carried_to_the_next(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let stand_in: Arc<dyn Transport> = Arc::new(StandIn::default());
    let service = Client::new(stand_in, Some("t".to_owned()));
    let (view, cx) = cx
        .add_window_view(|window, cx| ExploreView::build(Some(service), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    let first = cx.read(|cx| view.read(cx).listings[0].clone());
    cx.update(|window, cx| {
        let note = view.read(cx).note.clone();
        note.update(cx, |note, cx| note.set_value("for the first", window, cx));
        view.update(cx, |view, cx| view.show(first, cx));
    });
    cx.run_until_parked();
    assert_eq!(
        cx.read(|cx| view.read(cx).note.read(cx).value().to_string()),
        ""
    );
}

#[gpui::test]
fn signed_out_the_page_offers_the_services_sign_in_and_names_its_host(cx: &mut TestAppContext) {
    cx.update(gpui_kit::component::init);
    let stand_in: Arc<dyn Transport> = Arc::new(StandIn::default());
    let service = Client::new(stand_in, None);
    let (view, cx) = cx
        .add_window_view(|window, cx| ExploreView::build(Some(service), Runner::Here, window, cx));
    cx.update(|_, cx| view.update(cx, ExploreView::open_page));
    cx.run_until_parked();
    let page = cx.read(|cx| {
        view.read(cx)
            .sign_in
            .clone()
            .expect("offered")
            .authorize_endpoint
    });
    assert_eq!(connect::host_of(&page), "id.test");
}
