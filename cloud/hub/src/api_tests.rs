//! The plan's acceptance scenarios (§16) as a client meets them, and hostile input.

use super::*;
use crate::sqlite::Database;

struct Hub {
    db: Database,
}

impl Hub {
    fn new() -> Self {
        Self {
            db: Database::in_memory().expect("opens"),
        }
    }

    fn token(&self, user: &str) -> String {
        self.db
            .issue_token(&user.into(), 0, 1_000_000)
            .expect("issued")
    }

    fn send(&self, token: &str, method: &str, path: &str, body: &Value) -> Response {
        handle(
            &self.db,
            1000,
            Request {
                method,
                path,
                query: "",
                bearer: Some(token),
                idempotency_key: None,
                body: body.to_string().as_bytes(),
            },
        )
    }

    /// An active public project; returns its id.
    fn project(&self, owner: &str, slug: &str) -> String {
        let made = self.send(
            owner,
            "POST",
            "/v1/projects",
            &json!({ "slug": slug, "name": slug, "visibility": "public" }),
        );
        assert_eq!(made.status, 200, "{:?}", made.body);
        let id = made.body["id"].as_str().expect("id").to_owned();
        let path = format!("/v1/projects/{id}/publish");
        let listed = self.send(owner, "POST", &path, &json!({}));
        assert_eq!(listed.status, 200, "{:?}", listed.body);
        assert_eq!(listed.body["review"]["state"], "checked");
        id
    }
}

#[test]
fn the_repository_is_the_owners_to_set_and_only_members_see_it() {
    let hub = Hub::new();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "demo");
    let path = format!("/v1/projects/{id}/repository");
    let to = json!({ "revision": 2, "repository": "acme/charts" });
    assert_eq!(hub.send(&ann, "PUT", &path, &to).status, 403);
    let done = hub.send(&owner, "PUT", &path, &to);
    assert_eq!(
        (done.status, &done.body["repository"]),
        (200, &json!("acme/charts"))
    );
    assert_eq!(hub.send(&owner, "PUT", &path, &to).status, 409);
    let bad = json!({ "revision": 3, "repository": "https://evil.test/a/b" });
    assert_eq!(hub.send(&owner, "PUT", &path, &bad).status, 400);
    let outsider = hub.send(&ann, "GET", &format!("/v1/projects/{id}"), &json!({}));
    assert_eq!(outsider.status, 200);
    assert!(!outsider.body.to_string().contains("acme"));
}

#[test]
fn the_directory_is_searched_as_typed_and_what_is_mine_is_only_mine() {
    let hub = Hub::new();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "demo");
    let listing = format!("/v1/projects/{id}/listing");
    let edit = json!({
        "revision": 2, "name": "Chart maker",
        "about": { "description": "Draws charts", "category": "tool", "tags": ["plotting"] },
    });
    assert_eq!(hub.send(&ann, "PUT", &listing, &edit).status, 403);
    assert_eq!(hub.send(&owner, "PUT", &listing, &edit).status, 200);
    assert_eq!(
        hub.send(&owner, "PUT", &listing, &edit).status,
        409,
        "the revision moved on"
    );
    let search = |query: &str| {
        let found = handle(
            &hub.db,
            1000,
            Request {
                method: "GET",
                path: "/v1/directory",
                query,
                bearer: None,
                idempotency_key: None,
                body: b"",
            },
        );
        assert_eq!(found.status, 200);
        found.body["projects"].as_array().expect("list").clone()
    };
    let hit = search("q=chart+m%61ker&category=tool");
    assert_eq!(hit.len(), 1);
    assert_eq!(hit[0]["about"]["tags"], json!(["plotting"]));
    assert!(hit[0].get("policy").is_none(), "only the listing is public");
    assert!(search("q=chart&category=game").is_empty());

    let asked = hub.send(
        &ann,
        "POST",
        &format!("/v1/projects/{id}/join-requests"),
        &json!({}),
    );
    assert_eq!(asked.status, 200, "{:?}", asked.body);
    let mine = hub.send(&ann, "GET", "/v1/mine", &json!({}));
    assert_eq!(mine.body["projects"], json!([]));
    assert_eq!(mine.body["requests"][0]["project"]["slug"], "demo");
    assert!(
        mine.body["requests"][0]["request"]
            .get("decided_by")
            .is_none()
    );
    let owners = hub.send(&owner, "GET", "/v1/mine", &json!({}));
    assert_eq!(owners.body["projects"][0]["role"], "owner");
    assert_eq!(owners.body["requests"], json!([]));
    let standing = hub.send(&ann, "GET", &format!("/v1/projects/{id}/me"), &json!({}));
    assert_eq!(standing.body["role"], Value::Null);
    assert!(standing.body["request"]["id"].is_string());
}

#[test]
fn only_the_person_offered_ownership_is_told_of_it() {
    let hub = Hub::new();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "demo");
    let invite = json!({ "user": "ann", "role": "admin" });
    assert_eq!(
        hub.send(
            &owner,
            "POST",
            &format!("/v1/projects/{id}/invitations"),
            &invite
        )
        .status,
        200
    );
    let accepted = hub.send(
        &ann,
        "POST",
        &format!("/v1/projects/{id}/invitations/accept"),
        &json!({}),
    );
    assert_eq!(accepted.status, 200, "{:?}", accepted.body);
    let offer = json!({ "user": "ann", "confirmed": true });
    let made = hub.send(
        &owner,
        "POST",
        &format!("/v1/projects/{id}/owner/offer"),
        &offer,
    );
    assert_eq!(made.status, 200, "{:?}", made.body);
    let me = format!("/v1/projects/{id}/me");
    assert_eq!(
        hub.send(&ann, "GET", &me, &json!({})).body["offered_ownership"],
        true
    );
    assert_eq!(
        hub.send(&owner, "GET", &me, &json!({})).body["offered_ownership"],
        false
    );
}

#[test]
fn signing_out_ends_that_token_only() {
    let hub = Hub::new();
    let (first, second) = (hub.token("ann"), hub.token("ann"));
    assert_eq!(
        hub.send(&first, "POST", "/v1/sign-out", &json!({})).status,
        200
    );
    assert_eq!(hub.send(&first, "GET", "/v1/me", &json!({})).status, 401);
    assert_eq!(hub.send(&second, "GET", "/v1/me", &json!({})).status, 200);
}

#[test]
fn ask_approve_and_two_reviewers_racing() {
    let hub = Hub::new();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "demo");
    let asked = hub.send(
        &ann,
        "POST",
        &format!("/v1/projects/{id}/join-requests"),
        &json!({ "note": "hello" }),
    );
    assert_eq!(asked.status, 200, "{:?}", asked.body);
    let request = asked.body["id"].as_str().expect("id").to_owned();
    let decide = format!("/v1/join-requests/{request}/decide");
    let own = hub.send(
        &ann,
        "POST",
        &decide,
        &json!({ "revision": 1, "approve_as": "admin" }),
    );
    assert_eq!(
        own.status, 403,
        "a requester cannot decide their own request"
    );
    let approve = json!({ "revision": 1, "approve_as": "contributor" });
    assert_eq!(hub.send(&owner, "POST", &decide, &approve).status, 200);
    let second = hub.send(&owner, "POST", &decide, &json!({ "revision": 1 }));
    assert_eq!(second.status, 409);
}

#[test]
fn a_changed_id_reads_nothing_and_a_removed_members_old_token_is_useless() {
    let hub = Hub::new();
    let (owner, dev, eve) = (hub.token("owner"), hub.token("dev"), hub.token("eve"));
    let made = hub.send(
        &eve,
        "POST",
        "/v1/projects",
        &json!({ "slug": "eves", "name": "e" }),
    );
    assert_eq!(made.status, 200);
    let secret = hub.send(
        &owner,
        "POST",
        "/v1/projects",
        &json!({ "slug": "secret", "name": "s" }),
    );
    let secret = secret.body["id"].as_str().expect("id").to_owned();
    // Private: the same answer as a project that does not exist.
    for tail in ["", "/members", "/audit", "/join-requests"] {
        let real = hub.send(
            &eve,
            "GET",
            &format!("/v1/projects/{secret}{tail}"),
            &json!({}),
        );
        let none = hub.send(&eve, "GET", &format!("/v1/projects/nope{tail}"), &json!({}));
        assert_eq!(real, none, "{tail}");
        assert_eq!(real.status, 404);
    }
    let id = hub.project(&owner, "demo");
    let invite = format!("/v1/projects/{id}/invitations");
    let body = json!({ "user": "dev", "role": "contributor" });
    assert_eq!(hub.send(&owner, "POST", &invite, &body).status, 200);
    let accept = format!("{invite}/accept");
    assert_eq!(hub.send(&dev, "POST", &accept, &json!({})).status, 200);
    let members = format!("/v1/projects/{id}/members");
    assert_eq!(hub.send(&dev, "GET", &members, &json!({})).status, 200);
    let status = format!("{members}/dev/status");
    let removed = json!({ "status": "removed" });
    assert_eq!(hub.send(&owner, "PUT", &status, &removed).status, 200);
    assert_eq!(hub.send(&dev, "GET", &members, &json!({})).status, 403);
}

#[test]
fn who_is_asking_comes_from_the_token_never_the_body() {
    let hub = Hub::new();
    let (owner, eve) = (hub.token("owner"), hub.token("eve"));
    let id = hub.project(&owner, "demo");
    let claim =
        json!({ "user": "owner", "role": "owner", "caller": "owner", "lifecycle": "archived" });
    let tried = hub.send(&eve, "PUT", &format!("/v1/projects/{id}/lifecycle"), &claim);
    assert_eq!(
        tried.status, 400,
        "a body that names who is asking is refused outright, not read"
    );
    // The same call with only what it takes is still not Eve's to make.
    let plain = hub.send(
        &eve,
        "PUT",
        &format!("/v1/projects/{id}/lifecycle"),
        &json!({ "lifecycle": "archived" }),
    );
    assert_ne!(
        plain.status, 200,
        "claiming to be the owner changes nothing"
    );
    let public = hub.send(&eve, "GET", &format!("/v1/projects/{id}"), &json!({}));
    assert_eq!(public.status, 200);
    assert_eq!(
        public.body.get("policy"),
        None,
        "outsiders get the listing only"
    );
}

#[test]
fn no_token_or_a_wrong_one_gets_only_the_directory() {
    let hub = Hub::new();
    let owner = hub.token("owner");
    hub.project(&owner, "demo");
    let get = |path, bearer| {
        handle(
            &hub.db,
            1000,
            Request {
                method: "GET",
                path,
                bearer,
                ..Request::default()
            },
        )
    };
    let listed = get("/v1/directory", None);
    assert_eq!(listed.status, 200);
    assert_eq!(listed.body["projects"].as_array().map(Vec::len), Some(1));
    assert_eq!(get("/v1/me", None).status, 401);
    assert_eq!(get("/v1/me", Some("vivs_forged")).status, 401);
}

#[test]
fn hostile_bodies_and_paths_are_refused_without_trouble() {
    let hub = Hub::new();
    let owner = hub.token("owner");
    let id = hub.project(&owner, "demo");
    let raw = |method, path: &str, body: &[u8]| {
        handle(
            &hub.db,
            1000,
            Request {
                method,
                path,
                bearer: Some(&owner),
                body,
                ..Request::default()
            },
        )
        .status
    };
    let invite = format!("/v1/projects/{id}/invitations");
    let deep = "[".repeat(10_000);
    for body in [&b""[..], b"{", b"null", b"[]", b"\xff\xfe", deep.as_bytes()] {
        assert_eq!(raw("POST", "/v1/projects", body), 400);
        assert_eq!(raw("POST", &invite, body), 400);
    }
    let odd = br#"{"user":"../../etc","role":"viewer"}"#;
    assert_eq!(raw("POST", &invite, odd), 400);
    let unknown = br#"{"user":"a","role":"root"}"#;
    assert_eq!(raw("POST", &invite, unknown), 400);
    for path in [
        "/",
        "/v1",
        "/v1/projects/../..",
        "/v2/me",
        "/v1/join-requests/x/decide/y",
    ] {
        assert_eq!(raw("GET", path, b""), 404, "{path}");
    }
    assert_eq!(raw("DELETE", "/v1/me", b""), 404);
}

#[test]
fn a_person_edits_their_own_page_and_nobody_elses() {
    let hub = Hub::new();
    let (ann, bob) = (hub.token("ann"), hub.token("bob"));
    let put = |token: &str, body: Value| hub.send(token, "PUT", "/v1/me", &body);
    let shown = put(
        &ann,
        json!({ "name": "Ann", "bio": "Writes Rust.\nLikes maps." }),
    );
    assert_eq!(shown.status, 200);
    assert_eq!(shown.body["name"], "Ann");
    assert_eq!(shown.body["edited"], true);
    assert_eq!(shown.body["bio"], "Writes Rust.\nLikes maps.");
    // A field left out is left alone.
    assert_eq!(put(&ann, json!({ "bio": "" })).body["name"], "Ann");
    // Whose page it is comes from the token: a body that names someone else is refused, not obeyed.
    assert_eq!(put(&ann, json!({ "user": "bob", "bio": "x" })).status, 400);
    assert_eq!(put(&ann, json!({ "avatar": "../../x" })).status, 400);
    // A picture is a path in the caller's own folder of the file bucket, of the right kind; nothing else is kept.
    for bad in [
        "bob/avatar-1.png",
        "ann/banner-1.png",
        "https://x.test/a.png",
    ] {
        assert_eq!(put(&ann, json!({ "avatar": bad })).status, 400, "{bad}");
    }
    let pictured = put(
        &ann,
        json!({ "avatar": "ann/avatar-17.png", "banner": "ann/banner-18.webp" }),
    );
    assert_eq!(pictured.status, 200);
    assert_eq!(pictured.body["avatar"], "ann/avatar-17.png");
    assert_eq!(pictured.body["banner"], "ann/banner-18.webp");
    let kept = put(&ann, json!({ "bio": "still here" }));
    assert_eq!(kept.body["avatar"], "ann/avatar-17.png", "left alone");
    assert!(put(&ann, json!({ "avatar": "" })).body["avatar"].is_null());
    assert_eq!(put(&ann, json!({ "name": "  " })).status, 400);
    assert_eq!(put(&ann, json!({ "bio": "a".repeat(501) })).status, 400);
    assert_eq!(put(&ann, json!({ "bio": "bell\u{7}" })).status, 400);
    let bobs = hub.send(&bob, "GET", "/v1/me", &json!({}));
    assert_eq!((bobs.status, bobs.body["name"].is_null()), (200, true));
    assert_eq!(
        bobs.body["edited"], false,
        "a page nobody saved is not edited"
    );
    assert_eq!(put("vivs_forged", json!({ "bio": "x" })).status, 401);
}

#[test]
fn a_projects_page_is_read_by_anyone_who_sees_it_and_changed_by_its_maintainers() {
    let hub = Hub::new();
    let (owner, ann) = (hub.token("owner"), hub.token("ann"));
    let id = hub.project(&owner, "paged");
    let page = format!("/v1/projects/{id}/page");

    let read = hub.send(&ann, "GET", &page, &json!(null));
    assert_eq!(read.status, 200, "{:?}", read.body);
    assert_eq!(read.body["can_edit"], false);
    assert_eq!(
        hub.send(&owner, "GET", &page, &json!(null)).body["can_edit"],
        true
    );

    // A stranger changes nothing.
    let video = json!({ "kind": "video", "url": "https://www.youtube.com/watch?v=x" });
    assert_eq!(
        hub.send(&ann, "POST", &format!("{page}/media"), &video)
            .status,
        403
    );

    let added = hub.send(&owner, "POST", &format!("{page}/media"), &video);
    assert_eq!(added.status, 200, "{:?}", added.body);
    let shot =
        json!({ "kind": "screenshot", "file": format!("{id}/shot-17.png"), "caption": "Home" });
    assert_eq!(
        hub.send(&owner, "POST", &format!("{page}/media"), &shot)
            .status,
        200
    );
    for bad in [
        json!({ "kind": "screenshot", "file": "other/shot-1.png" }),
        json!({ "kind": "video", "url": "javascript:alert(1)" }),
        json!({ "kind": "icon", "file": format!("{id}/shot-1.png") }),
        json!({ "kind": "sticker", "url": "https://a.com/x" }),
    ] {
        assert_eq!(
            hub.send(&owner, "POST", &format!("{page}/media"), &bad)
                .status,
            400,
            "{bad}"
        );
    }
    // A second icon replaces the first.
    for n in [1, 2] {
        let icon = json!({ "kind": "icon", "file": format!("{id}/icon-{n}.png") });
        assert_eq!(
            hub.send(&owner, "POST", &format!("{page}/media"), &icon)
                .status,
            200
        );
    }

    let entry = json!({ "version": "v1.0", "released_on": "2026-12-01", "notes": "First" });
    let written = hub.send(&owner, "POST", &format!("{page}/changes"), &entry);
    assert_eq!(written.status, 200, "{:?}", written.body);
    let bad_day = json!({ "version": "v1.1", "released_on": "2026-13-01", "notes": "" });
    assert_eq!(
        hub.send(&owner, "POST", &format!("{page}/changes"), &bad_day)
            .status,
        400
    );
    let change = written.body["id"].as_str().expect("id").to_owned();
    let edit = json!({ "version": "v1.0.1", "released_on": "2026-12-02", "notes": "First, fixed" });
    let path = format!("{page}/changes/{change}");
    assert_eq!(hub.send(&owner, "PUT", &path, &edit).status, 200);

    let seen = hub.send(&ann, "GET", &page, &json!(null)).body;
    let kinds: Vec<&str> = seen["media"]
        .as_array()
        .expect("media")
        .iter()
        .map(|m| m["kind"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(kinds, ["icon", "screenshot", "video"]);
    assert_eq!(seen["media"][0]["file"], format!("{id}/icon-2.png"));
    assert_eq!(seen["changes"][0]["version"], "v1.0.1");

    let video_id = added.body["id"].as_str().expect("id").to_owned();
    assert_eq!(
        hub.send(
            &owner,
            "DELETE",
            &format!("{page}/media/{video_id}"),
            &json!(null)
        )
        .status,
        200
    );
    assert_eq!(hub.send(&owner, "DELETE", &path, &json!(null)).status, 200);
    assert_eq!(hub.send(&owner, "DELETE", &path, &json!(null)).status, 404);
    let after = hub.send(&ann, "GET", &page, &json!(null)).body;
    assert_eq!(after["media"].as_array().map(Vec::len), Some(2));
    assert_eq!(after["changes"].as_array().map(Vec::len), Some(0));
}

#[test]
fn a_project_is_listed_only_after_its_check_passes_or_a_reviewer_approves() {
    let hub = Hub::new();
    hub.db.set_reviewers(vec!["rita".into()]);
    let (owner, ann, rita) = (hub.token("owner"), hub.token("ann"), hub.token("rita"));
    let made = hub.send(
        &owner,
        "POST",
        "/v1/projects",
        &json!({ "slug": "lure", "name": "Lure", "summary": "get it at https://bit.ly/x" }),
    );
    let id = made.body["id"].as_str().expect("id").to_owned();
    let at = |rest: &str| format!("/v1/projects/{id}/{rest}");

    // The old routes cannot list it past the check.
    assert_eq!(
        hub.send(
            &owner,
            "PUT",
            &at("lifecycle"),
            &json!({ "lifecycle": "active" })
        )
        .status,
        200
    );
    assert_eq!(
        hub.send(
            &owner,
            "PUT",
            &at("visibility"),
            &json!({ "visibility": "public" })
        )
        .status,
        409
    );

    // Publishing holds it, and what the app found can only add to that.
    assert_eq!(
        hub.send(&ann, "POST", &at("publish"), &json!({})).status,
        404,
        "hidden from her"
    );
    let held = hub.send(&owner, "POST", &at("publish"), &json!({ "findings": [] }));
    assert_eq!(held.status, 200, "{:?}", held.body);
    assert_eq!(held.body["review"]["state"], "held");
    assert_eq!(held.body["project"]["visibility"], "private");

    // Only a reviewer sees the queue and decides.
    assert_eq!(
        hub.send(&owner, "GET", "/v1/reviews", &json!({})).status,
        403
    );
    let queue = hub.send(&rita, "GET", "/v1/reviews", &json!({}));
    assert_eq!(queue.body["held"].as_array().map(Vec::len), Some(1));
    let decide = format!("/v1/reviews/{id}");
    assert_eq!(
        hub.send(&owner, "POST", &decide, &json!({ "approve": true }))
            .status,
        403
    );
    let approved = hub.send(
        &rita,
        "POST",
        &decide,
        &json!({ "approve": true, "note": "a docs link" }),
    );
    assert_eq!(approved.body["review"]["state"], "approved");
    assert_eq!(
        hub.send(&rita, "POST", &decide, &json!({ "approve": false }))
            .status,
        409
    );

    let listed = hub.send(&owner, "POST", &at("publish"), &json!({}));
    assert_eq!(listed.body["review"]["state"], "approved");
    assert_eq!(listed.body["project"]["visibility"], "public");

    // Once listed, new words are checked as they are written.
    let revision = listed.body["project"]["revision"]
        .as_u64()
        .expect("revision");
    let reword =
        |summary: &str| json!({ "revision": revision, "name": "Lure", "summary": summary });
    assert_eq!(
        hub.send(
            &owner,
            "PUT",
            &at("listing"),
            &reword("send your seed phrase")
        )
        .status,
        422
    );
    assert_eq!(
        hub.send(&owner, "PUT", &at("listing"), &reword("Draws charts"))
            .status,
        200
    );

    // A linked repository is read at a pushed commit; here nothing can read it, so it waits for a reviewer.
    let other = hub.project(&owner, "repo");
    let path = format!("/v1/projects/{other}/repository");
    hub.send(
        &owner,
        "PUT",
        &path,
        &json!({ "revision": 2, "repository": "acme/charts" }),
    );
    let publish = format!("/v1/projects/{other}/publish");
    assert_eq!(
        hub.send(&owner, "POST", &publish, &json!({ "sha": "main" }))
            .status,
        400,
        "a commit id"
    );
    let sha = "a".repeat(40);
    let checked = hub.send(&owner, "POST", &publish, &json!({ "sha": sha }));
    assert_eq!(checked.body["review"]["state"], "held");
    let own = hub.send(
        &owner,
        "GET",
        &format!("/v1/projects/{other}/review"),
        &json!({}),
    );
    assert_eq!(own.body["review"]["sha"], json!(sha));
}
