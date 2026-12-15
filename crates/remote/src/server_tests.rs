//! Tests for `server.rs`.

use super::*;

#[test]
fn a_credential_never_prints_its_key() {
    let c = Credential {
        provider: "openai".into(),
        key: "sk-secret-secret-secret".into(),
    };
    let shown = format!("{c:?}");
    assert!(!shown.contains("secret") && shown.contains("openai"));
}

/// A real server on a real socket: handshake, ping, snapshot, a refused generation, and stopping it.
#[tokio::test]
async fn a_client_can_shake_hands_ping_ask_for_a_snapshot_and_stop_the_server() {
    use crate::protocol::{ClientHello, client_hello};
    let session = format!("t{}", uuid::Uuid::new_v4().simple());
    let server = {
        let session = session.clone();
        tokio::spawn(async move { run(&session).await })
    };
    // The server binds in the background; wait until it answers.
    for _ in 0..50 {
        if crate::socket::is_listening(&session).await {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut c = crate::socket::connect(&session).await.expect("connects");
    write_frame(
        &mut c,
        &ClientMessage::Hello(client_hello(crate::CAP_WANTED)),
    )
    .await
    .expect("hello");
    let ServerMessage::Welcome(w) = read_frame(&mut c).await.expect("welcome") else {
        panic!("not a welcome")
    };
    assert!(crate::protocol::accept_welcome(w).is_ok());
    write_frame(&mut c, &ClientMessage::Ping { id: 9 })
        .await
        .expect("ping");
    assert_eq!(
        read_frame::<_, ServerMessage>(&mut c).await.expect("pong"),
        ServerMessage::Pong { id: 9 }
    );
    write_frame(
        &mut c,
        &ClientMessage::SnapshotRequest {
            workspace: Some("no-such-project".into()),
        },
    )
    .await
    .expect("snapshot");
    let ServerMessage::Snapshot { threads, runs, .. } = read_frame(&mut c).await.expect("snapshot")
    else {
        panic!("not a snapshot")
    };
    assert!(threads.is_empty() && runs.is_empty());

    // A client of another generation is told why and cut off.
    let mut old = crate::socket::connect(&session).await.expect("connects");
    let mut hello: ClientHello = client_hello(&[]);
    hello.generation = 0;
    write_frame(&mut old, &ClientMessage::Hello(hello))
        .await
        .expect("hello");
    let ServerMessage::Welcome(w) = read_frame(&mut old).await.expect("welcome") else {
        panic!("not a welcome")
    };
    assert_eq!(w.error.expect("refused").code, "generation");

    write_frame(&mut c, &ClientMessage::StopServer)
        .await
        .expect("stop");
    let ended = tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("stops in time")
        .expect("joins");
    assert!(ended.is_ok());
}

#[test]
fn modes_default_to_asking_and_thread_ids_cannot_name_a_path() {
    assert_eq!(mode_of("auto"), Mode::Auto);
    assert_eq!(mode_of("plan"), Mode::Plan);
    assert_eq!(mode_of("anything else"), Mode::Ask);
    assert!(store_id_ok("3f2a-91") && !store_id_ok("../x") && !store_id_ok(""));
}
