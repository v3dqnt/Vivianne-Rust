//! Calls to a paid service with this service's own key, for the people who use it. Its address is fixed when this
//! starts, redirects are not followed, and what fails is said without the key or what was sent.

use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::{Method, Url};
use serde_json::Value;

const TIMEOUT: Duration = Duration::from_secs(45);
const MOST_REPLY: usize = 4 * 1024 * 1024;

#[derive(Debug)]
pub struct Outside {
    base: Url,
    client: reqwest::Client,
}

/// It could not be reached, or answered with something that is not JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Away;

impl Outside {
    /// Calls go to `base`, each with `header: key`.
    ///
    /// # Errors
    /// The address is not `https` (or this machine, for tests), or the key cannot be sent.
    pub fn new(base: &str, header: &'static str, key: &str) -> Result<Self, String> {
        let base = Url::parse(base)
            .ok()
            .filter(|u| {
                u.scheme() == "https" || matches!(u.host_str(), Some("127.0.0.1" | "localhost"))
            })
            .ok_or("that is not an https address")?;
        let mut key = HeaderValue::from_str(key.trim()).map_err(|_| "that is not a key")?;
        key.set_sensitive(true);
        let client = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .default_headers(HeaderMap::from_iter([(
                HeaderName::from_static(header),
                key,
            )]))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { base, client })
    }

    /// `path` is the whole path; each part of it from outside goes through [`part`].
    pub async fn ask(
        &self,
        method: Method,
        path: &str,
        headers: &[(&'static str, &str)],
        body: Option<&Value>,
    ) -> Result<(u16, Value), Away> {
        let url = self.base.join(path).map_err(|_| Away)?;
        let mut request = self.client.request(method, url);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let away = |e: reqwest::Error| {
            let host = self.base.host_str().unwrap_or_default();
            eprintln!("viv-hub: {host}: {}", e.without_url());
            Away
        };
        let mut reply = request.send().await.map_err(away)?;
        let status = reply.status().as_u16();
        let mut bytes = Vec::new();
        while let Some(chunk) = reply.chunk().await.map_err(away)? {
            if bytes.len() + chunk.len() > MOST_REPLY {
                return Err(Away);
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.is_empty() {
            return Ok((status, Value::Null));
        }
        match serde_json::from_slice(&bytes) {
            Ok(said) => Ok((status, said)),
            // An error page of whatever stands in front of it.
            Err(_) if status >= 400 => Ok((status, Value::Null)),
            Err(_) => Err(Away),
        }
    }
}

/// One part of a path or one value of a query, whatever is in it.
pub fn part(text: &str) -> String {
    use std::fmt::Write as _;
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_') {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

#[cfg(test)]
pub(crate) mod fake {
    //! A service on this machine that answers as it is told to, and remembers what it was asked.

    use std::sync::{Arc, Mutex};

    use serde_json::Value;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    #[derive(Debug, Clone)]
    pub struct Asked {
        pub method: String,
        pub path: String,
        pub head: String,
        pub body: Value,
    }

    pub type Heard = Arc<Mutex<Vec<Asked>>>;

    /// Its address, and what it hears. It stops with the test's runtime.
    pub async fn start(
        reply: impl Fn(&Asked) -> (u16, Value) + Send + Sync + 'static,
    ) -> (String, Heard) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listens");
        let address = format!("http://{}", listener.local_addr().expect("bound"));
        let heard = Heard::default();
        let kept = heard.clone();
        tokio::spawn(async move {
            while let Ok((mut line, _)) = listener.accept().await {
                let mut bytes = Vec::new();
                let asked = loop {
                    let mut more = [0; 4096];
                    let n = line.read(&mut more).await.unwrap_or(0);
                    bytes.extend_from_slice(&more[..n]);
                    let text = String::from_utf8_lossy(&bytes).into_owned();
                    let Some((top, body)) = text.split_once("\r\n\r\n") else {
                        assert!(n > 0, "cut off");
                        continue;
                    };
                    let top = top.to_lowercase();
                    let length = top
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length: "))
                        .map_or(0, |n| n.parse().expect("a length"));
                    if body.len() < length {
                        continue;
                    }
                    let mut first = text.split(' ');
                    break Asked {
                        method: first.next().unwrap_or_default().to_owned(),
                        path: first.next().unwrap_or_default().to_owned(),
                        body: serde_json::from_str(body).unwrap_or(Value::Null),
                        head: top,
                    };
                };
                let (status, said) = reply(&asked);
                kept.lock().expect("kept").push(asked);
                let said = said.to_string();
                let text = format!(
                    "HTTP/1.1 {status} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{said}",
                    said.len()
                );
                let _ = line.write_all(text.as_bytes()).await;
            }
        });
        (address, heard)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_never_leaves_its_place() {
        assert_eq!(part("a/../b?c=ü&d"), "a%2F%2E%2E%2Fb%3Fc%3D%C3%BC%26d");
        assert!(Outside::new("http://example.com", "x-key", "k").is_err());
        assert!(Outside::new("https://example.com", "x-key", "a\nb").is_err());
        let kept = Outside::new("https://example.com", "x-key", "secret").unwrap();
        assert!(!format!("{kept:?}").contains("secret"));
    }
}
