use ring::rand::SystemRandom;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use serde_json::json;

use super::*;

/// A key made only for these tests. It signs nothing real.
const TEST_KEY: &str = "MIIEogIBAAKCAQEAvRsu5m2ANlOv8bAWohey9t9o7JyM2CX7tP6VUShKJt5zJ2FHtcIjcNZWPbKfeAGkXJvWh61i/ROyzP2wz83q1GfXlpf9vViDmPylbrshpeUYNH/EQw3Us9bHlX+w2exbSIgL4ELJg//rurWg2H3fe7YMatbBiizde1GLiTzB2OdpBMe3uj8UNmJI5rFTcdb2agIgNCFFPmnis6sB3tUyfEOEEQxvxxGGE3zxbu14Ntvqtbeye7osyQZrIgnjUUzlc+C2x+WugHcZKA62DeBB4zXu2dPMZhrKVhdu3FeOtvQLckweLzfLJuUae5P6vHRQjeD78VkcfUKeYpog4M2uKQIDAQABAoIBAAQbhIvFwhyr+azevccci6sYFC/bgKWrQYnfY7/lB6NLfqXS05trkZiAV1Q0voj9RCQs0F6XEgjcNiyEsCP7XYfqj4C6YW0M8KLQjglXMDZpwPpW8hzgvod/eUtSgDVjkGIFbnibCsR+uRCPpGQ/a6zEugVSD9cf/VmR3l2HP9ClwI1ACCWUej0KueMjeIx1temdzdaFnHzqjVTaanBIKD/cTfHMTU+l1RteYv2ViKiAa242P2C16dxXqnvCRLbKbWkwidDl3M840rVwp2uImMpbyV0adCAWWFg33fMxEkk7dqUiChBkXKrz8kuv2hdCUgaTAyEHLVbNQjZUDr0dN78CgYEA5kXUaIeO7CWPJcQD25oyv6pUXDOIyyLD/RdjH1YL3eX9tfeky6fnj7AATd4jXmD+mYJEJiO7cx6JUzUMx7/tdfVTYXseGvIi4efytWPnaRONcjtpQdrHJWMuuurwJdMJSp77yO8/PCBQ6jO3SAIcEPlFmKsjzRHeIv3/mvXr82sCgYEA0jvsUG/Pkiq6VRChHZNvolK/ZeNhiNmM2tZS+38O1RQPWV2b9Fa1SptT7kswBpYZCSbrqgZLxfBZ4F6C6Y/onbEYhvJg8PeCt22LE/Z9gmgltExxVXwLuKE5a4wmrAFdmiSRTyXRV9k9MSfqC9FhR2wi8ww+xpD2DwZR2zhPXbsCgYB3w/3z1/2H6QkI1WhEQXD/qvFxewQ80voomo9dbv2BDevlRsYZfly7qQifd1fh8IS7Bru3MoJ+H3XBJyhchABXh580ZjqEPUfTQzZDDZEAX8EDls7qB4XodiuJ4EPDCH4ep43BNl4nQY+UIA3FkANU+LEv9GMMd6yXepAE4r8zvQKBgDftDO5Q8Cz4BN2AMPwHLplF3fiixl17UgcdILIamL2COpsRVd1n+44/R9KKWdpGr55JpkNyrVGYoLAZNEYhrEXWyKmNbNBtZ26YS3kiBz1bqzwNYdDV0OBqszWy8M6tBlNtCuK9MrVl6utarN478t7nG10AkuqLwYk5qyjgD+zlAoGATGhvv0DMII07xABnH8ZiCOTyrrBKhloNo2A8tP0BkoBeGrcVTUDElmZZGWE0UHV5NDbKlJ/KmhI6+vWUh4G0ebjRIUxZNM/xNl8PDP6+LpBv8tpdm3z3ikrNPpkMz3wFmXsP6C8NXmwYzWJ34POJhebZCjIRS9JkotV1vjAhdZg=";
const ISSUER: &str = "https://clerk.example.com";
const SITE: &str = "https://www.example.com";
const NOW: u64 = 1_800_000_000_000;

fn pair() -> RsaKeyPair {
    let der = base64::engine::general_purpose::STANDARD
        .decode(TEST_KEY)
        .expect("base64");
    RsaKeyPair::from_der(&der).expect("key")
}

fn sign(pair: &RsaKeyPair, header: &Value, claims: &Value) -> String {
    let part = |v: &Value| URL_SAFE_NO_PAD.encode(serde_json::to_vec(v).expect("json"));
    let signed = format!("{}.{}", part(header), part(claims));
    let mut signature = vec![0; pair.public().modulus_len()];
    pair.sign(
        &RSA_PKCS1_SHA256,
        &SystemRandom::new(),
        signed.as_bytes(),
        &mut signature,
    )
    .expect("sign");
    format!("{signed}.{}", URL_SAFE_NO_PAD.encode(signature))
}

fn verifier() -> SessionVerifier {
    let public = RsaPublicKeyComponents::<Vec<u8>>::from(pair().public());
    let key = Key {
        id: "k1".to_owned(),
        modulus: public.n,
        exponent: public.e,
    };
    SessionVerifier::new(ISSUER, &[SITE.to_owned()])
        .expect("configured")
        .with_keys(vec![key], NOW)
}

fn claims() -> Value {
    json!({ "iss": ISSUER, "sub": "user_abc", "azp": SITE, "exp": NOW / 1000 + 60, "nbf": NOW / 1000 - 5 })
}

fn header() -> Value {
    json!({ "alg": "RS256", "kid": "k1", "typ": "JWT" })
}

fn verified(token: &str) -> Result<String, Failed> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("runtime");
    runtime.block_on(verifier().verify(token, NOW))
}

#[test]
fn a_token_from_the_issuer_for_the_site_is_accepted() {
    let token = sign(&pair(), &header(), &claims());
    assert_eq!(verified(&token).expect("accepted"), "user_abc");
}

#[test]
fn a_token_that_is_wrong_in_any_way_is_refused() {
    let pair = pair();
    let with = |change: &dyn Fn(&mut Value)| {
        let mut c = claims();
        change(&mut c);
        verified(&sign(&pair, &header(), &c)).is_err()
    };
    assert!(with(&|c| c["iss"] = json!("https://evil.example.com")));
    assert!(with(&|c| c["azp"] = json!("https://evil.example.com")));
    assert!(with(&|c| c["exp"] = json!(NOW / 1000 - 3600)));
    assert!(with(&|c| c["nbf"] = json!(NOW / 1000 + 3600)));
    assert!(with(&|c| c["sub"] = json!("a b")));
}

#[test]
fn only_rs256_signed_by_a_known_key_is_taken() {
    let pair = pair();
    // No algorithm choice: "none" and HMAC are refused before any key is looked at.
    for alg in ["none", "HS256"] {
        let token = sign(&pair, &json!({ "alg": alg, "kid": "k1" }), &claims());
        assert!(verified(&token).is_err());
    }
    // An unknown key id, and a changed payload under the old signature.
    let token = sign(&pair, &json!({ "alg": "RS256", "kid": "other" }), &claims());
    assert!(verified(&token).is_err());
    let good = sign(&pair, &header(), &claims());
    let mut forged = claims();
    forged["sub"] = json!("someone_else");
    let swapped = format!(
        "{}.{}.{}",
        good.split('.').next().expect("header"),
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(&forged).expect("json")),
        good.split('.').nth(2).expect("signature"),
    );
    assert!(verified(&swapped).is_err());
    assert!(verified("not.a.token").is_err());
    assert!(verified(&"a".repeat(MAX_TOKEN + 1)).is_err());
}

/// A phone app has no page, so Clerk leaves `azp` out. Anything else there is refused.
#[test]
fn a_token_without_a_page_is_from_the_app_and_one_with_a_strange_page_is_not() {
    let of = |azp: Option<Value>| {
        let mut claims = claims();
        match azp {
            Some(azp) => claims["azp"] = azp,
            None => {
                claims.as_object_mut().expect("claims").remove("azp");
            }
        }
        verified(&sign(&pair(), &header(), &claims))
    };
    assert_eq!(of(None).expect("the app"), "user_abc");
    for strange in [
        json!(""),
        json!(7),
        json!([SITE]),
        json!("https://evil.example.com"),
    ] {
        assert!(of(Some(strange)).is_err());
    }
}

#[test]
fn the_website_origins_must_be_plain_https_addresses() {
    for bad in ["http://www.example.com", "https://www.example.com/path", ""] {
        assert!(SessionVerifier::new(ISSUER, &[bad.to_owned()]).is_err());
    }
    assert!(SessionVerifier::new("http://clerk.example.com", &[SITE.to_owned()]).is_err());
}
