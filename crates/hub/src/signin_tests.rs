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
async fn what_is_not_a_sign_in_from_the_app_issues_nothing() {
    let db = Database::in_memory().expect("opens");
    let sign_ins = route("user_2abc");
    for (code, redirect, status) in [
        ("bad", HERE, 401),
        ("good", "https://evil.test/callback", 400),
        ("good", "http://127.0.0.1:5000/callback?x=1", 400),
        ("good", "http://127.0.0.1.evil.test:80/callback", 400),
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
