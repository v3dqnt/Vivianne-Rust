//! Signing in through the browser (RFC 8252, PKCE): listen on this machine, send the person to the provider, take
//! the code that comes back, and hand it to the hub. The app never holds the provider's tokens.

use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore as _;
use sha2::Digest as _;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use vivianne_projects::wire::{SignIn, SignInSettings, SignedIn};

use crate::{Client, Error, Transport, encoded};

/// How long the person has to finish in the browser.
const WAIT: Duration = Duration::from_mins(5);
const REQUEST_BYTES: usize = 8 * 1024;
/// The port the browser comes back to. One fixed address, because a provider may match the registered one exactly
/// (Clerk refused a changing port). It must be registered there as [`REDIRECT`].
const PORT: u16 = 47_831;
pub const REDIRECT: &str = "http://127.0.0.1:47831/callback";

fn random() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(verifier.as_bytes()))
}

fn decoded(value: &str) -> String {
    let mut out = Vec::new();
    let mut rest = value.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        rest = tail;
        match byte {
            b'+' => out.push(b' '),
            b'%' => match tail
                .get(..2)
                .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok())
            {
                Some(read) => {
                    out.push(read);
                    rest = &tail[2..];
                }
                None => out.push(b'%'),
            },
            other => out.push(other),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What a request line to the listener says. `None`: not our callback (a favicon, or another state), keep waiting.
fn callback(line: &str, state: &str) -> Option<Result<String, String>> {
    let target = line.strip_prefix("GET ")?.split(' ').next()?;
    let query = target.strip_prefix("/callback?")?;
    let value = |name: &str| {
        query
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .map(|(_, value)| decoded(value))
    };
    // Without our state it may be anyone's page poking the port.
    if value("state").as_deref() != Some(state) {
        return None;
    }
    Some(match value("code") {
        Some(code) => Ok(code),
        None => Err(match value("error").as_deref() {
            Some("access_denied") => "The sign-in was cancelled in the browser.".to_owned(),
            // The provider's error code, kept to letters, digits and underscores: it is only ever shown to the person.
            other => {
                let code: String = other
                    .unwrap_or("none")
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .take(40)
                    .collect();
                format!("The sign-in didn't finish in the browser (the provider said: {code}).")
            }
        }),
    })
}

/// One sign-in under way: its page to open, and the listener that waits for the answer.
#[derive(Debug)]
pub struct Attempt {
    /// Open this in the browser.
    pub url: String,
    listener: TcpListener,
    state: String,
    verifier: String,
    redirect_uri: String,
}

impl Attempt {
    /// # Errors
    /// The provider's page is not `https`, or no port can be listened on.
    pub async fn begin(settings: &SignInSettings) -> Result<Self, String> {
        let endpoint = reqwest::Url::parse(&settings.authorize_endpoint)
            .ok()
            .filter(|u| u.scheme() == "https" && u.query().is_none())
            .ok_or("The service gave a sign-in page that isn't https.")?;
        let listener = TcpListener::bind(("127.0.0.1", PORT)).await.map_err(|e| {
            format!("Couldn't wait for the browser on port {PORT}; another sign-in or program may be using it: {e}")
        })?;
        let redirect_uri = REDIRECT.to_owned();
        let (state, verifier) = (random(), random());
        let url = format!(
            "{endpoint}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={state}&code_challenge={}&code_challenge_method=S256",
            encoded(&settings.client_id),
            encoded(&redirect_uri),
            encoded(&settings.scope),
            challenge(&verifier),
        );
        Ok(Self {
            url,
            listener,
            state,
            verifier,
            redirect_uri,
        })
    }

    async fn code(&self) -> Result<String, String> {
        loop {
            let (mut stream, _) = self.listener.accept().await.map_err(|e| e.to_string())?;
            let mut buffer = vec![0u8; REQUEST_BYTES];
            let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buffer)).await;
            let Ok(Ok(read)) = read else {
                continue;
            };
            let request = String::from_utf8_lossy(&buffer[..read]);
            let Some(found) = callback(request.lines().next().unwrap_or_default(), &self.state)
            else {
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
                continue;
            };
            // Fixed words: nothing from the address is put into the page.
            let body = if found.is_ok() {
                "Signed in. You can close this tab and go back to Vivianne."
            } else {
                "The sign-in didn't finish. Go back to Vivianne to try again."
            };
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(reply.as_bytes()).await;
            return found;
        }
    }

    /// Waits for the browser and returns the code, the PKCE verifier and the redirect address, without handing them to
    /// the hub. For looking at what the provider's tokens are (`examples/clerk_probe.rs`); signing in goes through
    /// [`Attempt::finish`], where the hub exchanges the code.
    ///
    /// # Errors
    /// Nothing came back in time, or the person cancelled.
    pub async fn take_code(self) -> Result<(String, String, String), String> {
        let code = tokio::time::timeout(WAIT, self.code())
            .await
            .map_err(|_| "Nothing came back from the browser in five minutes.".to_owned())??;
        Ok((code, self.verifier, self.redirect_uri))
    }

    /// Waits for the browser, then has the hub finish the sign-in.
    ///
    /// # Errors
    /// Nothing came back in time, the person cancelled, or the hub refused.
    pub async fn finish<T: Transport>(self, client: &Client<T>) -> Result<SignedIn, String> {
        let code = tokio::time::timeout(WAIT, self.code())
            .await
            .map_err(|_| "Nothing came back from the browser in five minutes.".to_owned())??;
        let sign_in = SignIn {
            code,
            code_verifier: self.verifier.clone(),
            redirect_uri: self.redirect_uri.clone(),
        };
        client.sign_in(&sign_in).await.map_err(|error| match error {
            Error::SignedOut => "The service did not accept the sign-in.".to_owned(),
            other => other.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_callback_with_our_state_counts() {
        let ok = callback("GET /callback?code=a%2Fb&state=s1 HTTP/1.1", "s1");
        assert_eq!(ok, Some(Ok("a/b".to_owned())));
        assert_eq!(
            callback("GET /callback?code=x&state=other HTTP/1.1", "s1"),
            None
        );
        assert_eq!(callback("GET /favicon.ico HTTP/1.1", "s1"), None);
        assert_eq!(
            callback("POST /callback?code=x&state=s1 HTTP/1.1", "s1"),
            None
        );
        let cancelled = callback("GET /callback?error=access_denied&state=s1 HTTP/1.1", "s1");
        assert!(cancelled.is_some_and(|c| c.is_err_and(|why| why.contains("cancelled"))));
    }

    #[test]
    fn the_registered_address_is_the_one_listened_on() {
        assert_eq!(REDIRECT, format!("http://127.0.0.1:{PORT}/callback"));
    }

    #[test]
    fn the_challenge_is_the_s256_of_the_verifier_and_each_attempt_is_new() {
        // RFC 7636, appendix B.
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_ne!(random(), random());
        assert_eq!(random().len(), 43);
    }
}
