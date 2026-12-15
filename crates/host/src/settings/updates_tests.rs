use base64::Engine as _;

use super::*;

/// The signed test file from the signature library's own tests: the contents are the four bytes `test`.
const TEST_KEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
const TEST_SIG: &str = "untrusted comment: signature from minisign secret key
RWQf6LRCGA9i59SLOFxz6NxvASXDJeRtuZykwQepbDEGt87ig1BNpWaVWuNrm73YiIiJbq71Wi+dP9eKL8OC351vwIasSSbXxwA=
trusted comment: timestamp:1555779966\tfile:test
QtKMXWyYcwdpZAlPF7tE2ENJkRd1ujvKjlj1m9RtHTBnZPa5WKU5uWRs5GoP5M/VqE81QFuMKI5k/SfNQUaOAA==";

/// The tests below that touch the one shared state take turns.
static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn b64(text: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(text)
}

fn key() -> String {
    b64(&format!(
        "untrusted comment: minisign public key E7620F1842B4E81F\n{TEST_KEY}"
    ))
}

#[test]
fn a_later_version_is_newer_and_a_release_is_later_than_its_prereleases() {
    assert!(is_newer("0.1.0", "0.0.1"));
    assert!(is_newer("v1.10.0", "1.9.9"));
    assert!(!is_newer("1.9.1", "1.9.1"));
    assert!(!is_newer("1.0.0", "1.0.1"));
    assert!(is_newer("1.9.1", "1.9.1-rc1"));
    assert!(!is_newer("1.9.1-rc1", "1.9.1"));
    assert!(is_newer("1.9.1-rc2", "1.9.1-rc1"));
    assert!(is_newer("2", "1.9.9"));
}

#[test]
fn only_a_file_that_matches_its_signature_passes() {
    assert!(verify(b"test", &key(), &b64(TEST_SIG)).is_ok());
    assert!(verify(b"Test", &key(), &b64(TEST_SIG)).is_err());
    assert!(verify(b"test", "not base64!", &b64(TEST_SIG)).is_err());
    assert!(verify(b"test", &key(), &b64("untrusted comment: nonsense")).is_err());
    // The release key as it ships decodes, so a build with a damaged one would fail here.
    assert!(PublicKey::decode(&decode_text(PUBLIC_KEY).unwrap()).is_ok());
}

#[test]
fn file_names_are_cleaned_and_the_feed_is_only_trusted_over_https() {
    assert_eq!(
        file_name("https://x.test/a/Vivianne_1.0.0_x64-setup.exe?token=1").as_deref(),
        Some("Vivianne_1.0.0_x64-setup.exe")
    );
    assert!(file_name("https://x.test/a/..%2f..%2fevil").is_none());
    assert!(file_name("https://x.test/").is_none());
    assert!(fetchable("https://github.com/x"));
    assert!(fetchable("http://127.0.0.1:9/feed.json"));
    assert!(!fetchable("http://example.com/feed.json"));
    assert_eq!(
        origin_of("https://host.test:8443/a/b.json"),
        "https://host.test:8443/"
    );
}

fn feed(version: &str, url: &str) -> Feed {
    let mut platforms = HashMap::new();
    platforms.insert(
        "windows-x86_64".to_owned(),
        Platform {
            url: url.to_owned(),
            signature: "sig".to_owned(),
        },
    );
    Feed {
        version: version.to_owned(),
        notes: Some("Fixes".to_owned()),
        pub_date: None,
        platforms,
    }
}

#[test]
fn a_feed_is_settled_into_current_available_or_not_for_this_computer() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let own = "https://github.com/v3dqnt/vivianne-releases/releases/download/v2/App.exe";
    settle(&feed("2.0.0", own), DEFAULT_FEED, "1.0.0", "windows-x86_64");
    let s = status();
    assert_eq!(
        (s.state, s.latest.as_str(), s.notes.as_str()),
        (State::Available, "2.0.0", "Fixes")
    );

    settle(&feed("1.0.0", own), DEFAULT_FEED, "1.0.0", "windows-x86_64");
    assert_eq!(status().state, State::Current);

    settle(&feed("2.0.0", own), DEFAULT_FEED, "1.0.0", "linux-x86_64");
    assert!(status().message.contains("not for this computer"));

    settle(
        &feed("2.0.0", "https://evil.test/App.exe"),
        DEFAULT_FEED,
        "1.0.0",
        "windows-x86_64",
    );
    assert_eq!(status().state, State::Failed);
    assert!(with(|s| s.offer.is_none()));
}

/// A server on this machine that answers every request with `body`.
async fn serve(body: &'static [u8]) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut buffer = [0_u8; 2048];
            let _ = stream.read(&mut buffer).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes()).await;
            let _ = stream.write_all(body).await;
        }
    });
    format!("http://127.0.0.1:{port}/test")
}

#[tokio::test]
async fn a_download_is_kept_only_when_its_signature_matches() {
    let dir = std::env::temp_dir().join(format!("viv-update-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let url = serve(b"test").await;
    let good = Offer {
        url: url.clone(),
        signature: b64(TEST_SIG),
    };
    let path = fetch_file(&good, &key(), &dir).await.unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"test");
    assert_eq!(path.file_name().unwrap(), "test");
    // The same signed bytes offered under another release's name are refused: the signature names its file.
    assert!(verify_named(b"test", &key(), &b64(TEST_SIG), "Vivianne_0.0.1_setup.exe").is_err());

    let other = serve(b"tampered").await;
    let bad = Offer {
        url: other,
        signature: b64(TEST_SIG),
    };
    let why = fetch_file(&bad, &key(), &dir).await.unwrap_err();
    assert!(why.contains("signature"));
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().collect();
    assert!(
        left.is_empty(),
        "a file that does not match is not kept: {left:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_is_opened_unless_a_verified_download_is_waiting() {
    let _turn = TURN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    with(|s| s.status = Status::default());
    assert!(open_installer().is_err());
}
