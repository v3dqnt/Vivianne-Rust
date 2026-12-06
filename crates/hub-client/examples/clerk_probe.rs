//! One real sign-in, to see whether the provider's tokens can be used with Supabase. It prints the shape of each token
//! (its algorithm, claim names, lifetime, role) and what Supabase answers to it. It never prints a token, a user id
//! or a code.
//!
//! `cargo run -p vivianne-hub-client --example clerk_probe -- <https://ref.supabase.co> <publishable key> [<issuer> <client id>]`

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use vivianne_hub_client::signin::Attempt;
use vivianne_hub_client::{Client, Http, config};

fn part(token: &str, at: usize) -> Option<Value> {
    let bytes = URL_SAFE_NO_PAD.decode(token.split('.').nth(at)?).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn describe(name: &str, token: &str) -> bool {
    if token.split('.').count() != 3 {
        println!("{name}: not a JWT (an opaque token); Supabase cannot read it");
        return false;
    }
    let (Some(header), Some(claims)) = (part(token, 0), part(token, 1)) else {
        println!("{name}: looks like a JWT but does not decode");
        return false;
    };
    let mut names: Vec<&str> = claims
        .as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default();
    names.sort_unstable();
    let life = claims["exp"]
        .as_i64()
        .zip(claims["iat"].as_i64())
        .map(|(e, i)| e - i);
    println!(
        "{name}: JWT, alg {}, claims {names:?}",
        header["alg"].as_str().unwrap_or("?")
    );
    println!(
        "  role claim: {:?}, lifetime seconds: {life:?}, issuer: {}",
        claims["role"].as_str(),
        claims["iss"].as_str().unwrap_or("?")
    );
    true
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(supabase), Some(key)) = (args.next(), args.next()) else {
        return Err("usage: clerk_probe <supabase address> <publishable key>".into());
    };
    // With an issuer and a client id the hub is not asked: the hosted one may not have sign-in set up.
    let settings = if let (Some(issuer), Some(client_id)) = (args.next(), args.next()) {
        let document: Value = reqwest::get(format!(
            "{}/.well-known/openid-configuration",
            issuer.trim_end_matches('/')
        ))
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
        vivianne_projects::wire::SignInSettings {
            authorize_endpoint: document["authorization_endpoint"]
                .as_str()
                .ok_or("no authorization endpoint")?
                .to_owned(),
            client_id,
            scope: "openid profile".to_owned(),
        }
    } else {
        let hub = config::address().ok_or("no usable service address")?;
        let client = Client::new(Http::new(&hub)?, None);
        client.sign_in_settings().await.map_err(|e| e.to_string())?
    };
    let issuer = reqwest::Url::parse(&settings.authorize_endpoint).map_err(|e| e.to_string())?;
    let attempt = Attempt::begin(&settings).await?;
    println!("Open this in your browser and sign in:\n{}\n", attempt.url);
    let (code, verifier, redirect) = attempt.take_code().await?;
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| e.to_string())?;
    let found: Value = http
        .get(format!(
            "{}/.well-known/openid-configuration",
            issuer.origin().ascii_serialization()
        ))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    let endpoint = found["token_endpoint"]
        .as_str()
        .ok_or("no token endpoint")?;
    if reqwest::Url::parse(endpoint).map(|u| u.origin()) != Ok(issuer.origin()) {
        return Err("the token endpoint is somewhere else than the sign-in page".into());
    }
    let form = [
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &redirect),
        ("client_id", &settings.client_id),
        ("code_verifier", &verifier),
    ];
    let mut body_url = reqwest::Url::parse("http://form.invalid").map_err(|e| e.to_string())?;
    body_url.query_pairs_mut().extend_pairs(form);
    let reply = http
        .post(endpoint)
        .header("content-type", "application/x-www-form-urlencoded")
        .body(body_url.query().unwrap_or_default().to_owned())
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = reply.status();
    let body: Value = reply.json().await.unwrap_or(Value::Null);
    println!("token endpoint: {status}");
    let mut usable = Vec::new();
    for name in ["id_token", "access_token"] {
        if let Some(token) = body[name].as_str()
            && describe(name, token)
        {
            usable.push((name, token.to_owned()));
        }
    }
    println!(
        "scopes granted: {:?}, refresh token given: {}",
        body["scope"].as_str(),
        body["refresh_token"].is_string()
    );
    for (name, token) in usable {
        let answer = http
            .post(format!(
                "{}/rest/v1/rpc/swarm_claims_live",
                supabase.trim_end_matches('/')
            ))
            .header("apikey", &key)
            .header("authorization", format!("Bearer {token}"))
            .json(&serde_json::json!({ "p_project": "probe" }))
            .send()
            .await
            .map_err(|e| e.to_string())?;
        let code = answer.status();
        let said: Value = answer.json().await.unwrap_or(Value::Null);
        let message: String = said["message"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(120)
            .collect();
        println!("Supabase, with the {name}: {code} {message}");
    }
    println!(
        "\nReading it: 'No suitable key' or a message about the JWT means Supabase does not trust the token's key.\n'permission denied for function' means it was verified but treated as anonymous (no `role` claim).\nA 200, or a refusal from the function itself (for example 'not a member'), means it works."
    );
    Ok(())
}
