//! Tests for `ai_provider.rs`.

use futures::StreamExt;
use serde_json::json;

use super::*;

fn token(id: &str, delta: &str, done: bool, message: Option<AssistantMessage>) -> StreamTokenEvent {
    StreamTokenEvent {
        stream_id: id.into(),
        delta: delta.into(),
        done,
        message,
        is_thinking: false,
    }
}

fn message(
    stop_reason: &str,
    content: Vec<MessageContent>,
    error: Option<&str>,
) -> AssistantMessage {
    AssistantMessage {
        role: "assistant".into(),
        content,
        api: "x".into(),
        provider: "p".into(),
        model: "m".into(),
        usage: Usage::default(),
        stop_reason: stop_reason.into(),
        error_message: error.map(str::to_owned),
        timestamp: 0,
        diagnostics: None,
    }
}

async fn collect(
    events: &Events,
    tokens: Vec<StreamTokenEvent>,
) -> Vec<Result<ChatEvent, ProviderError>> {
    let stream = chat_events(events.subscribe(), "a".into());
    for t in tokens {
        events.emit(STREAM_TOKEN_EVENT, t).unwrap();
    }
    stream.collect().await
}

#[tokio::test]
async fn text_streams_then_tool_calls_then_done_and_other_streams_are_ignored() {
    let call = MessageContent::ToolCall(AiToolCall {
        id: "c1".into(),
        name: "read".into(),
        arguments: json!({"path": "a"}),
        thought_signature: None,
    });
    let done = message("toolUse", vec![call], None);
    let events = Events::new();
    let got = collect(
        &events,
        vec![
            token("b", "not mine", false, None),
            token("a", "Hel", false, None),
            StreamTokenEvent {
                is_thinking: true,
                ..token("a", "thinking", false, None)
            },
            token("a", "lo", false, None),
            token("a", "", true, Some(done)),
        ],
    )
    .await;
    let got: Vec<_> = got.into_iter().map(Result::unwrap).collect();
    let call = ToolCall {
        id: "c1".into(),
        name: "read".into(),
        args: json!({"path": "a"}),
    };
    assert_eq!(
        got,
        vec![
            ChatEvent::Text("Hel".into()),
            ChatEvent::Thought("thinking".into()),
            ChatEvent::Text("lo".into()),
            ChatEvent::ToolCall(call),
            ChatEvent::Done
        ]
    );
}

#[tokio::test]
async fn a_finished_call_reports_what_it_used_and_a_call_with_no_tokens_reports_nothing() {
    let mut counted = message("stop", vec![], None);
    counted.usage = Usage {
        input: 100,
        output: 20,
        cache_read: 5,
        cache_write: 1,
        total_tokens: 120,
        cost: None,
    };
    let events = Events::new();
    let got = collect(&events, vec![token("a", "hi", true, Some(counted))]).await;
    let got: Vec<_> = got.into_iter().map(Result::unwrap).collect();
    let [ChatEvent::Text(_), ChatEvent::Usage(spent), ChatEvent::Done] = got.as_slice() else {
        panic!("unexpected events: {got:?}")
    };
    assert_eq!(
        (
            spent.input,
            spent.output,
            spent.cache_read,
            spent.cache_write
        ),
        (100, 20, 5, 1)
    );
    assert_eq!((spent.provider.as_str(), spent.model.as_str()), ("p", "m"));
    assert_eq!(
        spent.cost, None,
        "a model with no known price is unknown, not free"
    );
}

#[tokio::test]
async fn a_failed_message_becomes_an_error() {
    let events = Events::new();
    let failed = message("error", vec![], Some("401 unauthorized"));
    let got = collect(&events, vec![token("a", "", true, Some(failed))]).await;
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].as_ref().unwrap_err().to_string(), "401 unauthorized");
}

#[test]
fn a_conversation_with_tools_becomes_the_old_layers_context() {
    let call = ToolCall {
        id: "c1".into(),
        name: "read".into(),
        args: json!({"path": "a"}),
    };
    let request = ChatRequest {
        model: "m".into(),
        system: Some("sys".into()),
        messages: vec![
            Message::new(Role::User, "hi"),
            Message::assistant("looking", vec![call]),
            Message::tool_result("c1", "contents"),
        ],
        tools: vec![ToolSpec {
            name: "read".into(),
            description: "reads".into(),
            parameters: json!({"type": "object"}),
        }],
        thinking: Thinking::Medium,
        images: Vec::new(),
    };
    let context = to_context(&request);
    assert_eq!(context.system_prompt.as_deref(), Some("sys"));
    assert_eq!(
        context.tools.unwrap()[0]["parameters"],
        json!({"type": "object"})
    );
    let roles: Vec<_> = context.messages.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["user", "assistant", "toolResult"]);
    assert!(matches!(
        context.messages[1].content_blocks[1],
        MessageContent::ToolCall(_)
    ));
    let result = &context.messages[2];
    assert_eq!(result.tool_call_id.as_deref(), Some("c1"));
    assert_eq!(result.tool_name.as_deref(), Some("read"));
}

#[test]
fn the_thinking_budget_always_fits_inside_the_reply_limit() {
    assert_eq!(thinking_budget_tokens(Thinking::Off), 0);
    for level in Thinking::ALL {
        assert!(thinking_budget_tokens(level) < max_output_tokens(level));
    }
}

#[test]
fn the_vercel_gateway_and_unknown_providers_resolve() {
    let gateway = AiProvider::new("vercel", None, None);
    let url = gateway.base_url_for(&gateway.spec().unwrap()).unwrap();
    assert_eq!(url, "https://ai-gateway.vercel.sh/v1");
    let unknown = AiProvider::new("nope", None, None);
    assert!(
        unknown
            .spec()
            .err()
            .unwrap()
            .to_string()
            .contains("unknown provider")
    );
}
