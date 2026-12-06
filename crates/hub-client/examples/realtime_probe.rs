//! Checks, without deploying anything, that Supabase accepts a token the hub's key signs. It signs one for a made-up
//! user, calls `swarm_claims_live` with it, and says what the answer means. It never prints the key or the token.
//!
//! The private key is read from the environment, so it is never in a command line or a file this program names:
//! `$env:HUB_REALTIME_KEY = Get-Content <key file> -Raw` (PowerShell), then
//! `cargo run -p vivianne-hub-client --example realtime_probe -- <https://ref.supabase.co> <publishable key>`

use serde_json::{Value, json};
use vivianne_hub::realtime::Minter;

#[tokio::main]
async fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (Some(supabase), Some(key)) = (args.next(), args.next()) else {
        return Err("usage: realtime_probe <https://ref.supabase.co> <publishable key>".into());
    };
    let private = std::env::var("HUB_REALTIME_KEY").map_err(|_| "set HUB_REALTIME_KEY first")?;
    let minter = Minter::from_jwk(&private).map_err(|e| e.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
    let (token, _) = minter.mint("probe_user", now)?;
    let answer = reqwest::Client::new()
        .post(format!(
            "{}/rest/v1/rpc/swarm_claims_live",
            supabase.trim_end_matches('/')
        ))
        .header("apikey", &key)
        .header("authorization", format!("Bearer {token}"))
        .json(&json!({ "p_project": "probe" }))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let status = answer.status();
    let said: Value = answer.json().await.unwrap_or(Value::Null);
    let message: String = said["message"]
        .as_str()
        .unwrap_or("")
        .chars()
        .take(120)
        .collect();
    println!("Supabase: {status} {message}");
    println!(
        "{}",
        match (status.as_u16(), message.as_str()) {
            (200, _) =>
                "ACCEPTED: the token was verified and the function ran as an authenticated user.",
            (_, m) if m.contains("permission denied") =>
                "VERIFIED BUT ANONYMOUS: Supabase trusts the key but did not read `role: authenticated`.",
            (401, m) if m.contains("key") || m.contains("JWT") || m.contains("signature") =>
                "REJECTED: Supabase does not trust this key. Check that the same key is imported as a JWT signing key and its `kid` matches.",
            (400..=499, _) =>
                "ACCEPTED, then refused by the function itself (for example not a member): that still means the token works.",
            _ => "UNCLEAR: read the status and message above.",
        }
    );
    Ok(())
}
