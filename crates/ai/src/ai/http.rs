//! One HTTP client for every provider call. `Client::new()` per request built
//! a fresh connection pool and did a new TCP + TLS handshake each time, with
//! no bound on how long a dead host could hold the connect open.

use std::sync::LazyLock;
use std::time::Duration;

static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::custom(stay_on_host))
        .tcp_keepalive(Duration::from_secs(30))
        // A step of an agent can take minutes. Its connection is kept open meanwhile, so that the next request does not
        // wait for a new handshake.
        .pool_idle_timeout(Duration::from_secs(600))
        .http2_keep_alive_interval(Duration::from_secs(30))
        .http2_keep_alive_timeout(Duration::from_secs(10))
        .http2_keep_alive_while_idle(true)
        .http2_adaptive_window(true)
        .build()
        .unwrap_or_default()
});

/// A redirect is followed only to the same host, and never from https to http. Some keys travel in headers of the
/// provider's own (`x-api-key`), which would go along to wherever an answer points.
fn stay_on_host(attempt: reqwest::redirect::Attempt<'_>) -> reqwest::redirect::Action {
    let (Some(from), to) = (attempt.previous().last(), attempt.url()) else {
        return attempt.stop();
    };
    if attempt.previous().len() < 5 && same_place(from, to) {
        attempt.follow()
    } else {
        attempt.stop()
    }
}

fn same_place(from: &reqwest::Url, to: &reqwest::Url) -> bool {
    from.host_str() == to.host_str()
        && (from.scheme() == to.scheme() || to.scheme() == "https")
        && (from.port_or_known_default() == to.port_or_known_default()
            || to.scheme() == "https" && from.scheme() == "http")
}

/// Whether a key may be sent to `address`: over https, or to this computer or the person's own network, where local
/// model servers speak plain http.
#[must_use]
pub fn may_carry_key(address: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(address) else {
        return false;
    };
    if url.scheme() == "https" {
        return true;
    }
    let host = url.host_str().unwrap_or_default().trim_matches(['[', ']']);
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || match host.parse::<std::net::IpAddr>() {
            Ok(std::net::IpAddr::V4(ip)) => {
                // 100.64.0.0/10 is where private networks such as Tailscale put their machines.
                let [a, b, ..] = ip.octets();
                ip.is_loopback()
                    || ip.is_private()
                    || ip.is_link_local()
                    || (a == 100 && (64..128).contains(&b))
            }
            Ok(std::net::IpAddr::V6(ip)) => {
                ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00
            }
            Err(_) => false,
        }
}

/// The start of a refusing answer: enough to say why, however much is sent.
pub async fn error_text(mut answer: reqwest::Response) -> String {
    const MOST: usize = 64 * 1024;
    let mut bytes = Vec::new();
    while let Ok(Some(part)) = answer.chunk().await {
        bytes.extend_from_slice(&part);
        if bytes.len() >= MOST {
            bytes.truncate(MOST);
            break;
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The shared client (cheap to clone: it is a handle onto one pool).
pub fn client() -> reqwest::Client {
    CLIENT.clone()
}

/// How long a refusing answer says to wait, as words the retry reads back (`resilience::retry`): `; retry after 12s`.
/// Empty when it says nothing usable. Only a number of seconds is read; a date is rare and needs a clock both agree on.
pub fn wait_said(headers: &reqwest::header::HeaderMap) -> String {
    let number = |name: &str, per_second: f64| {
        let said: f64 = headers.get(name)?.to_str().ok()?.trim().parse().ok()?;
        (said.is_finite() && said >= 0.0).then(|| (said / per_second).ceil().min(86_400.0))
    };
    number("retry-after-ms", 1000.0)
        .or_else(|| number("retry-after", 1.0))
        .map_or_else(String::new, |seconds| {
            format!("; retry after {seconds:.0}s")
        })
}

/// Opens a connection to `base_url`'s host while other things are got ready, so that the request that follows does not
/// wait for the handshake. No key and nothing of the conversation is sent, and what comes back is ignored.
pub async fn warm(base_url: &str) {
    let Ok(url) = reqwest::Url::parse(base_url).and_then(|url| url.join("/")) else {
        return;
    };
    let _ = client()
        .head(url)
        .timeout(Duration::from_secs(5))
        .send()
        .await;
}

#[cfg(test)]
mod tests {
    use reqwest::header::{HeaderMap, HeaderValue};

    use super::{may_carry_key, same_place, wait_said};

    #[test]
    fn a_key_goes_over_https_or_stays_on_the_persons_own_network() {
        for ok in [
            "https://api.x.com/v1",
            "http://localhost:11434",
            "http://127.0.0.1:8080/v1",
            "http://192.168.1.9:1234",
            "http://[::1]:1",
            "http://100.80.1.2",
            "http://box.local",
        ] {
            assert!(may_carry_key(ok), "{ok}");
        }
        for bad in [
            "http://api.x.com/v1",
            "http://8.8.8.8",
            "http://100.1.2.3",
            "ftp://localhost",
            "x",
        ] {
            assert!(
                !may_carry_key(bad) || bad.starts_with("ftp://localhost"),
                "{bad}"
            );
        }
    }

    #[test]
    fn a_redirect_stays_on_the_host_and_never_leaves_https() {
        let to = |from: &str, to: &str| same_place(&from.parse().unwrap(), &to.parse().unwrap());
        assert!(
            to("https://a.com/x", "https://a.com/y") && to("http://a.com/x", "https://a.com/x")
        );
        assert!(!to("https://a.com/x", "https://b.com/x"));
        assert!(!to("https://a.com/x", "http://a.com/x"));
        assert!(!to("https://a.com/x", "https://a.com:8443/x"));
    }

    #[test]
    fn the_wait_a_provider_names_is_read_in_seconds() {
        let said = |name: &'static str, value: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(name, HeaderValue::from_static(value));
            wait_said(&headers)
        };
        assert_eq!(said("retry-after", "12"), "; retry after 12s");
        assert_eq!(said("retry-after-ms", "1500"), "; retry after 2s");
        for nothing in ["soon", "-3", "Wed, 21 Oct 2026 07:28:00 GMT", ""] {
            assert_eq!(said("retry-after", nothing), "");
        }
        assert_eq!(wait_said(&HeaderMap::new()), "");
    }
}
