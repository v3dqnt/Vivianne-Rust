//! The minted token: who it names, what it can claim, and that Supabase's check (the public half) accepts it (R7).

use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};

use super::*;

fn parts(token: &str) -> (Value, Value, Vec<u8>, String) {
    let mut pieces = token.split('.');
    let (h, c, s) = (
        pieces.next().expect("header"),
        pieces.next().expect("claims"),
        pieces.next().expect("signature"),
    );
    assert!(pieces.next().is_none(), "three parts");
    let read = |p: &str| serde_json::from_slice(&B64.decode(p).expect("base64")).expect("json");
    (
        read(h),
        read(c),
        B64.decode(s).expect("base64"),
        format!("{h}.{c}"),
    )
}

fn public_of(private: &str) -> Vec<u8> {
    let jwk: Value = serde_json::from_str(private).expect("json");
    let (x, y) = (
        B64.decode(jwk["x"].as_str().expect("x")).expect("x"),
        B64.decode(jwk["y"].as_str().expect("y")).expect("y"),
    );
    [&[4_u8][..], &x, &y].concat()
}

#[test]
fn a_token_names_the_user_and_is_checked_by_the_public_key_alone() {
    let (private, shown) = generate("key-1").expect("a key");
    let minter = Minter::from_jwk(&private).expect("reads");
    let (token, expires) = minter.mint("user_2abc", 1_700_000_000_000).expect("token");
    let (header, claims, signature, signed) = parts(&token);
    assert_eq!(header["alg"], "ES256");
    assert_eq!(header["kid"], "key-1");
    assert_eq!(claims["sub"], "user_2abc");
    assert_eq!(claims["iat"], 1_700_000_000);
    assert_eq!(claims["exp"], 1_700_000_000 + LIFETIME_SECONDS);
    assert_eq!(expires, 1_700_000_000 + LIFETIME_SECONDS);
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public_of(&private))
        .verify(signed.as_bytes(), &signature)
        .expect("Supabase's check, with only what the public JWK holds");
    assert!(
        !shown.contains("\"d\""),
        "the public JWK holds no private part"
    );
}

#[test]
fn the_role_and_audience_are_always_authenticated_and_the_lifetime_is_short() {
    let (private, _) = generate("k").expect("a key");
    let minter = Minter::from_jwk(&private).expect("reads");
    for user in ["a", "user_2abc", "u.v-w_x"] {
        let (token, _) = minter.mint(user, 5_000).expect("token");
        let (_, claims, _, _) = parts(&token);
        assert_eq!(claims["role"], "authenticated");
        assert_eq!(claims["aud"], "authenticated");
        assert!(
            claims["exp"].as_u64().expect("exp") - claims["iat"].as_u64().expect("iat") <= 15 * 60
        );
        // Nothing else rides along: a claim that is not listed here would be one a caller could have chosen.
        let mut names: Vec<_> = claims
            .as_object()
            .expect("object")
            .keys()
            .cloned()
            .collect();
        names.sort();
        assert_eq!(names, ["aud", "exp", "iat", "iss", "role", "sub"]);
    }
}

#[test]
fn only_a_plain_user_id_gets_a_token() {
    let (private, _) = generate("k").expect("a key");
    let minter = Minter::from_jwk(&private).expect("reads");
    for user in [
        "",
        "a b",
        "a\"b",
        "service_role\",\"role\":\"service_role",
        &"x".repeat(65),
    ] {
        assert!(minter.mint(user, 0).is_err(), "{user:?}");
    }
}

#[test]
fn a_token_is_not_accepted_under_another_key() {
    let (private, _) = generate("k").expect("a key");
    let (other, _) = generate("k").expect("another key");
    let (token, _) = Minter::from_jwk(&private)
        .expect("reads")
        .mint("user_2abc", 0)
        .expect("token");
    let (_, _, signature, signed) = parts(&token);
    assert!(
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public_of(&other))
            .verify(signed.as_bytes(), &signature)
            .is_err()
    );
}

#[test]
fn a_key_that_is_not_a_private_es256_key_is_refused() {
    let (private, shown) = generate("k").expect("a key");
    let mut broken: Value = serde_json::from_str(&private).expect("json");
    for (field, value) in [
        ("kty", json!("RSA")),
        ("crv", json!("P-384")),
        ("d", json!("AAAA")),
        ("x", json!(7)),
    ] {
        let mut bad = broken.clone();
        bad[field] = value;
        assert_eq!(
            Minter::from_jwk(&bad.to_string()).unwrap_err(),
            KeyError::NotAKey,
            "{field}"
        );
    }
    // The public half alone cannot sign.
    assert_eq!(Minter::from_jwk(&shown).unwrap_err(), KeyError::NotAKey);
    // A scalar that does not belong with the public point.
    let (second, _) = generate("k").expect("a key");
    let second: Value = serde_json::from_str(&second).expect("json");
    broken["d"] = second["d"].clone();
    assert_eq!(
        Minter::from_jwk(&broken.to_string()).unwrap_err(),
        KeyError::NotAKey
    );
    // Without a `kid` Supabase cannot find the key.
    let mut unnamed: Value = serde_json::from_str(&private).expect("json");
    unnamed.as_object_mut().expect("object").remove("kid");
    assert_eq!(
        Minter::from_jwk(&unnamed.to_string()).unwrap_err(),
        KeyError::NoKeyId
    );
    assert!(Minter::from_jwk("not json").is_err());
}

#[test]
fn debug_never_shows_the_key() {
    let (private, _) = generate("visible-kid").expect("a key");
    let d = serde_json::from_str::<Value>(&private).expect("json")["d"]
        .as_str()
        .expect("d")
        .to_owned();
    let shown = format!("{:?}", Minter::from_jwk(&private).expect("reads"));
    assert!(shown.contains("visible-kid") && !shown.contains(&d));
}
