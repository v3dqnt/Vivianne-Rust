//! Makes the signing key for `POST /v1/realtime-token`: a new ES256 key pair.
//!
//! `cargo run -p vivianne-hub --example realtime_key -- <file for the private key> [kid]`
//!
//! The private JWK goes into the file, never to the screen, and the file is not overwritten. The public JWK and the
//! `kid` are printed. This key is as strong as Supabase's own service key once Supabase trusts it, so: put the file's
//! contents in the host's settings (Vercel, a Sensitive variable named `HUB_REALTIME_KEY`), import the same key into
//! Supabase as a standby JWT signing key, then delete the file. Never paste it into a chat, a ticket or a repository.

use std::io::Write as _;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let file = args
        .next()
        .ok_or("give the file to write the private key to")?;
    let kid = args.next().unwrap_or_else(|| {
        // Dated, so a later key is told apart from this one.
        let days = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 86_400);
        format!("viv-hub-{days}")
    });
    let (private, public) = vivianne_hub::realtime::generate(&kid)?;
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
        .map_err(|e| format!("{file}: {e}"))?;
    out.write_all(private.as_bytes())
        .map_err(|e| e.to_string())?;
    println!("kid: {kid}\npublic key (safe to show): {public}\nprivate key: written to {file}");
    Ok(())
}
