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
        let waiting = *self.waiting.lock().unwrap();
        let own = json!({ "id": "r1", "project": "p1", "note": "", "revision": 1,
            "created_at": 1, "expires_at": 2 });
        let body = match (request.method, request.path.as_str()) {
            ("GET", "/v1/directory") => json!({ "projects": [listing()] }),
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
    let (view, cx) =
        cx.add_window_view(|window, cx| ExploreView::build(Some(service), false, window, cx));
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
