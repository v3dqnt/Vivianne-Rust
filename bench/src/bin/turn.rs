//! One turn of the agent loop with a model that answers at once, so only our own work is timed.

use async_trait::async_trait;
use futures::StreamExt;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use vivianne_bench::{emit, isolated, ms, stats};
use vivianne_core::{Message, Thinking, ToolCall};
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};
use vivianne_runtime::{Agent, coding_system_prompt};
use vivianne_tools::Toolbox;

struct Fake {
    chunks: usize,
    tool: bool,
    calls: AtomicUsize,
}

#[async_trait]
impl Provider for Fake {
    fn id(&self) -> &str {
        "fake"
    }
    async fn stream(&self, _: &ChatRequest) -> Result<EventStream, ProviderError> {
        let n = self.calls.fetch_add(1, Ordering::Relaxed);
        let mut events: Vec<Result<ChatEvent, ProviderError>> = (0..self.chunks)
            .map(|_| Ok(ChatEvent::Text("tok ".into())))
            .collect();
        if self.tool && n.is_multiple_of(2) {
            events.push(Ok(ChatEvent::ToolCall(ToolCall {
                id: format!("c{n}"),
                name: "read".into(),
                args: serde_json::json!({"path": "a.txt"}),
            })));
        }
        events.push(Ok(ChatEvent::Done));
        Ok(Box::pin(futures::stream::iter(events)))
    }
}

fn history(n: usize) -> Vec<Message> {
    (0..n)
        .map(|i| {
            let role = if i + 1 == n || (n - 1 - i).is_multiple_of(2) {
                "user"
            } else {
                "assistant"
            };
            let text = format!(
                "message {i}: {}",
                "the parser drops the last line when the input has no newline. ".repeat(12)
            );
            serde_json::from_value(serde_json::json!({"role": role, "text": text})).unwrap()
        })
        .collect()
}

#[tokio::main]
async fn main() {
    vivianne_tools::confinement::run_sandbox_helper_if_asked();
    let home = isolated();
    let ws = home.parent().unwrap().join("ws-turn");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("a.txt"), "hello\n").unwrap();
    let start = Instant::now();
    let (mut build, mut prompt) = (vec![], vec![]);
    for _ in 0..20 {
        let t = Instant::now();
        let s = coding_system_prompt(&ws);
        prompt.push(ms(t));
        let t = Instant::now();
        let tb = Toolbox::coding(&ws);
        std::hint::black_box(Agent::new(
            Arc::new(Fake {
                chunks: 1,
                tool: false,
                calls: 0.into(),
            }),
            "fake-1",
            Some(s),
            tb,
        ));
        build.push(ms(t));
    }
    emit(
        "turn",
        "coding_system_prompt",
        "empty project",
        &prompt,
        None,
        "built per agent",
    );
    emit(
        "turn",
        "build agent + coding toolbox",
        "-",
        &build,
        None,
        "per chat opened",
    );

    for &h in &[2usize, 200, 2000] {
        let mut per = vec![];
        for &chunks in &[100usize, 1000, 10_000] {
            for tool in [false, true] {
                if tool && chunks != 100 {
                    continue;
                }
                let fake = Arc::new(Fake {
                    chunks,
                    tool,
                    calls: 0.into(),
                });
                let agent = Agent::new(
                    fake.clone(),
                    "fake-1",
                    Some("You are a test.".into()),
                    Toolbox::coding(&ws),
                );
                agent.set_context_window(Some(2_000_000));
                let base = history(h - 1);
                let (mut a, mut f) = (vec![], vec![]);
                let g = Instant::now();
                while a.len() < 30 && (g.elapsed().as_secs() < 6 || a.len() < 8) {
                    let mut hist = base.clone();
                    hist.push(history(1).remove(0));
                    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
                    let drain = tokio::spawn(async move {
                        let mut n = 0usize;
                        while rx.recv().await.is_some() {
                            n += 1;
                        }
                        n
                    });
                    let before = fake.calls.load(Ordering::Relaxed);
                    let t = Instant::now();
                    agent
                        .run(&mut hist, &tx, Thinking::default())
                        .await
                        .unwrap();
                    drop(tx);
                    let seen = drain.await.unwrap();
                    a.push(ms(t));
                    assert!(seen >= chunks, "events {seen}");
                    assert_eq!(
                        fake.calls.load(Ordering::Relaxed) - before,
                        if tool { 2 } else { 1 }
                    );
                    fake.calls.store(0, Ordering::Relaxed);
                    let t = Instant::now();
                    let mut text = String::new();
                    for _ in 0..if tool { 2 } else { 1 } {
                        let mut s = fake
                            .stream(&ChatRequest {
                                model: "x".into(),
                                system: None,
                                messages: vec![],
                                tools: vec![],
                                thinking: Thinking::default(),
                                images: vec![],
                            })
                            .await
                            .unwrap();
                        while let Some(e) = s.next().await {
                            if let Ok(ChatEvent::Text(x)) = e {
                                text.push_str(&x);
                            }
                        }
                    }
                    std::hint::black_box(text);
                    f.push(ms(t));
                    fake.calls.store(0, Ordering::Relaxed);
                }
                let name = if tool {
                    "turn with one read tool call (2 model calls)"
                } else {
                    "text-only turn"
                };
                emit(
                    "turn",
                    name,
                    &format!("history {h}, {chunks} chunks"),
                    &a,
                    Some(&f),
                    "fake provider, zero delay; no checkpoint save, change recorder or edit history attached; floor = drain same stream",
                );
                if !tool {
                    per.push((chunks as f64, stats(&a).0));
                }
            }
        }
        let slope = (per[2].1 - per[0].1) / (per[2].0 - per[0].0);
        emit(
            "turn",
            "stream cost per chunk (slope 100->10000)",
            &format!("history {h}"),
            &[slope],
            None,
            &format!("intercept {:.3} ms per turn", per[0].1 - slope * per[0].0),
        );
        eprintln!("history {h} done {:?}", start.elapsed());
    }
}
