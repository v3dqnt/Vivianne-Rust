//! The sign-in route against a stand-in provider: no network (R7).

use super::*;
use crate::sqlite::Database;

struct StandIn(&'static str);

#[async_trait]
impl IdentityProvider for StandIn {
    async fn settings(&self) -> Result<SignInSettings, Failed> {
        Ok(SignInSettings {
            authorize_endpoint: "https://id.test/oauth/authorize".to_owned(),
            client_id: "client".to_owned(),
            scope: SCOPE.to_owned(),
        })
    }

    async fn identify(&self, sign_in: &SignIn) -> Result<Identity, Failed> {
        if sign_in.code != "good" {
            return Err(Failed::Refused);
        }
        Ok(Identity {
            subject: self.0.to_owned(),
            name: Some("Ann".to_owned()),
            username: Some("ann-gh".to_owned()),
            avatar: Some("https://img.test/a.png".to_owned()),
        })
    }
}

fn route(subject: &'static str) -> SignIns {
    SignIns::new(Some(Box::new(StandIn(subject))))
}

fn body(code: &str, redirect: &str) -> Vec<u8> {
    json!({ "code": code, "code_verifier": "v".repeat(43), "redirect_uri": redirect })
        .to_string()
        .into_bytes()
}

const HERE: &str = "http://127.0.0.1:5000/callback";

#[tokio::test]
async fn a_good_code_gets_a_token_the_service_then_accepts() {
    let db = Database::in_memory().expect("opens");
    let done = route("user_2abc")
        .handle(&db, 1_000, "POST", &body("good", HERE))
        .await;
    assert_eq!(done.status, 200, "{:?}", done.body);
    assert_eq!(
        (done.body["user"].as_str(), done.body["name"].as_str()),
        (Some("user_2abc"), Some("Ann"))
    );
    let token = done.body["token"].as_str().expect("token");
    assert_eq!(
        db.name_of(&"user_2abc".into()).expect("read"),
        Some("Ann".to_owned())
    );
    assert_eq!(
        db.user_of(token, 2_000).expect("read"),
        Some("user_2abc".into())
    );
}

#[tokio::test]
async fn the_phone_app_signs_in_by_its_own_address() {
    let db = Database::in_memory().expect("opens");
    let done = route("user_2abc")
        .handle(&db, 1_000, "POST", &body("good", "vivianne://callback"))
        .await;
    assert_eq!(done.status, 200, "{:?}", done.body);
    let token = done.body["token"].as_str().expect("token");
    assert_eq!(
        db.user_of(token, 2_000).expect("read"),
        Some("user_2abc".into())
    );
}

#[tokio::test]
async fn what_is_not_a_sign_in_from_the_app_issues_nothing() {
    let db = Database::in_memory().expect("opens");
    let sign_ins = route("user_2abc");
    for (code, redirect, status) in [
        ("bad", HERE, 401),
        ("good", "https://evil.test/callback", 400),
        ("good", "http://127.0.0.1:5000/callback?x=1", 400),
        ("good", "http://127.0.0.1.evil.test:80/callback", 400),
        ("good", "vivianne://callback/", 400),
        ("good", "vivianne://callback?x=1", 400),
        ("good", "vivianne://callback.evil", 400),
        ("good", "vivianne://other", 400),
        ("good", "VIVIANNE://callback", 400),
        ("bad", "vivianne://callback", 401),
    ] {
        let done = sign_ins.handle(&db, 0, "POST", &body(code, redirect)).await;
        assert_eq!(done.status, status, "{redirect}");
        assert!(done.body.get("token").is_none());
    }
    // A provider's id that is not a user id is refused rather than stored.
    let odd = route("a/b")
        .handle(&db, 0, "POST", &body("good", HERE))
        .await;
    assert_eq!(odd.status, 401);
    let off = SignIns::new(None).handle(&db, 0, "GET", b"").await;
    assert_eq!(off.status, 404);
}

#[test]
fn only_an_https_issuer_and_a_public_client_id_are_taken() {
    assert!(Oidc::new("https://name.clerk.accounts.dev/", "abc").is_ok());
    for (issuer, id) in [
        ("http://name.clerk.accounts.dev", "abc"),
        ("https://me@evil.test", "abc"),
        ("name.clerk.accounts.dev", "abc"),
        ("https://id.test", "sk_live_x"),
        ("https://id.test", " "),
    ] {
        assert!(Oidc::new(issuer, id).is_err(), "{issuer} {id}");
    }
    assert_eq!(form(&[("a", "x y&z"), ("b", "1")]), "a=x+y%26z&b=1");
}

#[test]
fn a_discovery_document_must_name_every_endpoint_on_the_issuers_own_origin() {
    let issuer = Url::parse("https://id.test").expect("url");
    let document = json!({
        "authorization_endpoint": "https://id.test/oauth/authorize",
        "token_endpoint": "https://id.test/oauth/token",
        "userinfo_endpoint": "https://id.test/oauth/userinfo",
    });
    let found = Endpoints::read(&document, &issuer).expect("all there");
    assert_eq!(found.userinfo.as_str(), "https://id.test/oauth/userinfo");
    let mut missing = document.clone();
    missing
        .as_object_mut()
        .expect("object")
        .remove("userinfo_endpoint");
    assert_eq!(
        Endpoints::read(&missing, &issuer).err(),
        Some("userinfo_endpoint")
    );
    for elsewhere in [
        "https://evil.test/oauth/token",
        "http://id.test/oauth/token",
        "https://id.test:444/t",
    ] {
        let mut moved = document.clone();
        moved["token_endpoint"] = elsewhere.into();
        assert_eq!(
            Endpoints::read(&moved, &issuer).err(),
            Some("token_endpoint"),
            "{elsewhere}"
        );
    }
}

#[test]
fn who_signed_in_is_the_sub_with_a_name_where_there_is_one() {
    let read = |reply: Value| Identity::read(&reply).map(|i| (i.subject, i.name));
    assert_eq!(
        read(json!({ "sub": "user_1", "name": " ", "preferred_username": "ann" })),
        Some(("user_1".to_owned(), Some("ann".to_owned())))
    );
    assert_eq!(
        read(json!({ "sub": "user_1" })),
        Some(("user_1".to_owned(), None))
    );
    for none in [
        json!({ "name": "Ann" }),
        json!({ "sub": "" }),
        json!({ "sub": 7 }),
    ] {
        assert_eq!(read(none), None);
    }
}

fn with_realtime() -> SignIns {
    let (private, _) = crate::realtime::generate("k1").expect("a key");
    SignIns::new(None).with_realtime(Minter::from_jwk(&private).expect("reads"))
}

#[allow(clippy::unnecessary_wraps)] // the shape the host hands the route: `None` is "no token sent"
fn who(db: &Database, token: &str, now: u64) -> Option<Stored<Option<UserId>>> {
    Some(db.user_of(token, now))
}

#[test]
fn a_signed_in_person_gets_a_short_token_for_themselves_only() {
    let db = Database::in_memory().expect("opens");
    let token = db
        .issue_token(&"user_2abc".into(), 1_000, 60_000)
        .expect("issues");
    let done = with_realtime().realtime_token(2_000, "POST", who(&db, &token, 2_000));
    assert_eq!(done.status, 200, "{:?}", done.body);
    let jwt = done.body["token"].as_str().expect("token");
    let claims: Value = serde_json::from_slice(
        &base64::Engine::decode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            jwt.split('.').nth(1).expect("claims"),
        )
        .expect("base64"),
    )
    .expect("json");
    assert_eq!(
        (claims["sub"].as_str(), claims["role"].as_str()),
        (Some("user_2abc"), Some("authenticated"))
    );
    assert_eq!(
        done.body["expires_at"],
        2 + crate::realtime::LIFETIME_SECONDS
    );
}

#[test]
fn the_channel_address_and_publishable_key_come_with_the_token_only_when_given() {
    let db = Database::in_memory().expect("opens");
    let token = db
        .issue_token(&"user_2abc".into(), 1_000, 60_000)
        .expect("issues");
    let bare = with_realtime().realtime_token(2_000, "POST", who(&db, &token, 2_000));
    assert!(bare.body.get("url").is_none() && bare.body.get("key").is_none());
    let told = with_realtime()
        .with_channel("https://ref.supabase.co/", "sb_publishable_x")
        .realtime_token(2_000, "POST", who(&db, &token, 2_000));
    assert_eq!(told.body["url"], "https://ref.supabase.co");
    assert_eq!(told.body["key"], "sb_publishable_x");
}

#[test]
fn no_token_gets_nothing_signed() {
    let db = Database::in_memory().expect("opens");
    let routes = with_realtime();
    // No Authorization header, a token the service never issued, an expired one, and one that was signed out.
    assert_eq!(routes.realtime_token(0, "POST", None).status, 401);
    assert_eq!(
        routes
            .realtime_token(0, "POST", who(&db, "vivs_nope", 0))
            .status,
        401
    );
    let token = db
        .issue_token(&"user_2abc".into(), 0, 1_000)
        .expect("issues");
    assert_eq!(
        routes
            .realtime_token(5_000, "POST", who(&db, &token, 5_000))
            .status,
        401
    );
    let live = db
        .issue_token(&"user_2abc".into(), 0, 100_000)
        .expect("issues");
    db.revoke_token(&live).expect("revokes");
    assert_eq!(
        routes
            .realtime_token(10, "POST", who(&db, &live, 10))
            .status,
        401
    );
}

#[test]
fn it_is_off_without_a_key_and_only_a_post() {
    let db = Database::in_memory().expect("opens");
    let token = db
        .issue_token(&"user_2abc".into(), 0, 60_000)
        .expect("issues");
    let off = SignIns::new(None);
    assert!(!off.realtime_on());
    assert_eq!(
        off.realtime_token(1, "POST", who(&db, &token, 1)).status,
        404
    );
    assert_eq!(
        with_realtime()
            .realtime_token(1, "GET", who(&db, &token, 1))
            .status,
        404
    );
}

#[test]
fn the_provider_s_reply_gives_a_name_a_handle_and_only_a_safe_picture() {
    let read = |v: Value| Identity::read(&v).expect("reads");
    let full = read(
        json!({ "sub": "u1", "name": "Ann Lee", "preferred_username": "annlee", "picture": "https://img.clerk.com/x.png" }),
    );
    assert_eq!(
        (
            full.name.as_deref(),
            full.username.as_deref(),
            full.avatar.as_deref()
        ),
        (
            Some("Ann Lee"),
            Some("annlee"),
            Some("https://img.clerk.com/x.png")
        )
    );
    // A GitHub account with no display name: the handle stands in.
    let bare = read(json!({ "sub": "u1", "name": "", "preferred_username": "annlee" }));
    assert_eq!((bare.name.as_deref(), bare.avatar), (Some("annlee"), None));
    for bad in [
        "http://img.test/a.png",
        "https://user:pw@img.test/a.png",
        "javascript:alert(1)",
        "https://img.test/a b.png",
        "data:image/png;base64,AAAA",
        &format!("https://img.test/{}", "a".repeat(500)),
    ] {
        assert_eq!(
            read(json!({ "sub": "u1", "picture": bad })).avatar,
            None,
            "{bad}"
        );
    }
    assert!(
        Identity::read(&json!({ "name": "x" })).is_none(),
        "no `sub`, no one"
    );
}

#[test]
fn a_flood_of_sign_ins_does_not_stop_the_channel_token() {
    let db = Database::in_memory().expect("opens");
    let token = db.issue_token(&"ann".into(), 0, 60_000).expect("issues");
    let routes = with_realtime();
    // Every sign-in slot is taken, as when the provider is slow.
    let _held = routes
        .slots
        .try_acquire_many(u32::try_from(AT_ONCE).expect("small"))
        .expect("free");
    assert_eq!(
        routes.realtime_token(1, "POST", who(&db, &token, 1)).status,
        200
    );
}

async fn ask(
    routes: &SignIns,
    who: Option<Stored<Option<UserId>>>,
    method: &str,
    body: Value,
) -> Response {
    routes
        .picture_ticket(1, method, who, body.to_string().as_bytes())
        .await
}

#[tokio::test]
async fn a_picture_address_is_asked_for_only_by_a_signed_in_person_and_only_for_their_own_kinds() {
    let db = Database::in_memory().expect("opens");
    let token = db
        .issue_token(&"user_2abc".into(), 0, 60_000)
        .expect("issues");
    let off = route("user_2abc");
    let on = route("user_2abc").with_pictures(
        crate::pictures::Uploads::new("https://nowhere.invalid", "key").expect("builds"),
    );
    let signed = || who(&db, &token, 1);
    let good = json!({ "kind": "avatar", "ext": "png" });
    // Not set up: nothing is asked of any storage. Wrong method, no sign-in, and a token nobody issued.
    assert_eq!(ask(&off, signed(), "POST", good.clone()).await.status, 404);
    assert_eq!(ask(&on, signed(), "GET", good.clone()).await.status, 404);
    assert_eq!(ask(&on, None, "POST", good.clone()).await.status, 401);
    assert_eq!(
        ask(&on, who(&db, "vivs_nope", 1), "POST", good.clone())
            .await
            .status,
        401
    );
    // What may be asked for: an avatar or a banner, of a kind of file the bucket takes; nothing else is looked at.
    for bad in [
        json!({ "kind": "cover", "ext": "png" }),
        json!({ "kind": "avatar", "ext": "svg" }),
        json!({ "kind": "avatar", "ext": "png", "path": "user_bob/avatar-1.png" }),
        json!({ "kind": "avatar" }),
    ] {
        assert_eq!(
            ask(&on, signed(), "POST", bad.clone()).await.status,
            400,
            "{bad}"
        );
    }
}
