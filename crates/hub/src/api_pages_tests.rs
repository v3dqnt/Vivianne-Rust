//! More tests for `api_tests.rs`.

use super::*;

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
