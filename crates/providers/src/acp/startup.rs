//! From a connected agent to a running turn. Opening a session can take an agent many seconds, and Stop has to
//! work during that as much as during the turn.

use std::future::Future;
use std::sync::Arc;

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use super::conn::Conn;
use super::registry::Harness;
use super::session;
use super::turn::{self, AcpEvent, Outcome, TurnEnd, TurnRequest};
use serde_json::Value;

/// `None` once `cancel` is pulled, dropping whatever `work` was waiting for.
pub(super) async fn unless_stopped<T>(
    cancel: &CancellationToken,
    work: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => None,
        done = work => Some(done),
    }
}

/// How a turn ends when it was stopped before the agent was given anything.
pub(super) fn stopped_before_starting() -> TurnEnd {
    TurnEnd {
        outcome: Outcome::Stopped,
        reply: String::new(),
    }
}

/// Opens the thread's session on `conn` and runs the turn in it.
#[allow(clippy::too_many_arguments)]
pub(super) async fn open_and_run(
    conn: &Arc<Conn>,
    harness: &Harness,
    thread: &str,
    cwd: &str,
    servers: &[Value],
    request: &TurnRequest<'_>,
    events: &mpsc::UnboundedSender<AcpEvent>,
    cancel: &CancellationToken,
) -> Result<TurnEnd, String> {
    let opening = session::open_session(conn, harness, thread, cwd, servers);
    let Some(session) = unless_stopped(cancel, opening).await else {
        return Ok(stopped_before_starting());
    };
    let session = session?;
    super::models::grant_wish(conn, harness, &session).await?;
    Ok(turn::run(conn, harness, &session, thread, request, events, cancel).await)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::acp::conn::testing::{harness, peer};
    use crate::acp::turn::PromptPart;

    #[tokio::test]
    async fn stop_works_while_the_agent_is_still_opening_a_session() {
        let (conn, mut agent) = peer("mock");
        let greeted = tokio::spawn({
            let conn = conn.clone();
            async move { crate::acp::conn::handshake(&conn, &harness("a")).await }
        });
        agent.hello_version(2, json!({}), json!([])).await;
        assert!(greeted.await.is_ok_and(|r| r.is_ok()));

        let cancel = CancellationToken::new();
        let turn = tokio::spawn({
            let (conn, cancel) = (conn.clone(), cancel.clone());
            async move {
                let (events, _heard) = mpsc::unbounded_channel();
                let prompt = [PromptPart::Text("go".to_owned())];
                let request = TurnRequest {
                    prompt: &prompt,
                    earlier: &[],
                    plan_mode: false,
                    bypass: true,
                    mcp_servers: &[],
                    own: None,
                };
                let thread = session::DELEGATE.to_owned() + "startup";
                open_and_run(
                    &conn,
                    &harness("a"),
                    &thread,
                    ".",
                    &[],
                    &request,
                    &events,
                    &cancel,
                )
                .await
            }
        });
        let asked = agent.recv().await;
        assert_eq!(asked["method"], "session/new", "{asked}");
        cancel.cancel();
        let end = tokio::time::timeout(Duration::from_secs(2), turn).await;
        assert!(
            matches!(&end, Ok(Ok(Ok(end))) if end.outcome == Outcome::Stopped),
            "it waited for the agent instead of stopping"
        );
        assert!(agent.next_within(100).await.is_none(), "no prompt");
    }
}
