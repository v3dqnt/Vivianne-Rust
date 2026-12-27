//! Handing work over, each test in a home of its own: what asks, what the person's picks change, and what comes back.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::{StreamExt as _, stream};
use serde_json::{Value, json};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::UnboundedReceiver;
use vivianne_core::context::ContextSource;
use vivianne_core::{Message, Mode, Role, Thinking, ToolCall};
use vivianne_projects::jobs::{Model, Seat};
use vivianne_providers::{ChatEvent, ChatRequest, EventStream, Provider, ProviderError};
use vivianne_runtime::orchestration::{self, Caller};
use vivianne_runtime::origin::{By, Handed, Origin, Stands};
use vivianne_runtime::store::{self, SavedThread};
use vivianne_runtime::{Gate, Judged};
use vivianne_tools::confinement::Confinement;

use super::hand::{self, Choices};
use super::page::{self, Hand};
use super::policy::Policy;
use crate::app::{App, AppUpdate};
use crate::work::local::{self, Means, Work};
use crate::work::tests::in_own_home;

fn choices() -> Choices {
    let model = |id: &str, name: &str| Model {
        id: id.to_owned(),
        name: name.to_owned(),
        children: Vec::new(),
        thinking: vec!["low".to_owned(), "high".to_owned()],
        modes: None,
    };
    let seat = |id: &str, name: &str, models| Seat {
        id: id.to_owned(),
        name: name.to_owned(),
        kind: "api".to_owned(),
        models,
        modes: None,
    };
    let mut choices = Choices::now();
    choices.seats = vec![
        seat(
            "openai",
            "OpenAI",
            vec![model("gpt-5", "GPT 5"), model("gpt-5-mini", "GPT 5 mini")],
        ),
        seat(
            "harness",
            "Coding agents",
            vec![model("claude-acp", "Claude Code")],
        ),
    ];
    choices.usual = Some(("openai".to_owned(), "usual".to_owned()));
    choices
}

pub(super) fn project(name: &str) -> std::path::PathBuf {
    let path = vivianne_ai::paths::viv_home().unwrap().join(name);
    std::fs::create_dir_all(&path).unwrap();
    vivianne_runtime::projects::add_folder(&path).unwrap();
    path
}

pub(super) fn thread(id: &str, workspace: &std::path::Path, provider: &str, origin: Origin) {
    store::save(&SavedThread {
        id: id.to_owned(),
        workspace: workspace.display().to_string(),
        title: format!("The {id}"),
        title_source: "user".to_owned(),
        provider: provider.to_owned(),
        model: "demo".to_owned(),
        mode: Mode::Auto,
        updated_at: store::now(),
        history: vec![
            Message::new(Role::User, "hello"),
            Message::assistant("hi", vec![]),
        ],
        parent: None,
        origin,
    })
    .unwrap();
}

#[test]
fn the_persons_picks_beat_the_models_words_and_the_card_shows_what_will_run() {
    if !in_own_home() {
        return;
    }
    project("shop");
    project("blog");
    let choices = choices();
    let id = |name: &str| {
        let found = choices.projects.iter().find(|(f, _)| f.name == name);
        found.unwrap().0.id.clone()
    };
    let args = json!({ "kind": "superbot", "title": "T", "task": "Do it", "project": "shop",
        "model": "claude", "thinking": "low" });
    let hand: Hand = serde_json::from_value(json!({
        "project": id("blog"), "model": { "seat": "openai", "id": "gpt-5" }, "thinking": "high"
    }))
    .unwrap();
    let plan = hand::resolve(&args, &hand, &choices, "a").unwrap();
    assert!(plan.work.code, "a project makes it coding work");
    assert_eq!(plan.work.order.project, Some(id("blog")));
    assert_eq!(plan.work.order.model, "gpt-5");
    assert_eq!(plan.work.order.thinking.as_deref(), Some("high"));
    for shown in [
        "Project: blog",
        "Model: GPT 5 (OpenAI)",
        "Thinking: high",
        "Do it",
        "this computer",
    ] {
        assert!(plan.card.contains(shown), "{shown}: {}", plan.card);
    }

    let why = |args: Value| hand::resolve(&args, &Hand::default(), &choices, "a").unwrap_err();
    let base = |key: &str, value: &str| {
        let mut args = json!({ "kind": "code", "title": "T", "task": "t" });
        args[key] = json!(value);
        args
    };
    assert!(why(base("model", "gemini")).contains("GPT 5"));
    assert!(why(base("model", "gpt")).contains("Which model"));
    assert!(why(base("place", "cloud")).contains("cloud"));
    assert!(why(base("task", &"x".repeat(5000))).contains("longer"));
    assert!(why(base("thread", "nothing")).contains("No conversation"));
    thread(
        "talk",
        &super::folder(),
        "demo",
        Origin {
            bot: true,
            ..Origin::default()
        },
    );
    assert!(why(base("thread", "talk")).contains("with you"));
}

fn caller(thread: &str) -> Caller {
    Caller {
        thread: thread.to_owned(),
        mode: Mode::Auto,
        folder: super::folder(),
        model: None,
        provider: None,
        confinement: Confinement::default(),
        team: false,
        member: None,
        depth: 0,
    }
}

fn judged(policy: &Policy, asker: &str, kind: &str, mode: Mode) -> Judged {
    let call = ToolCall {
        id: "c".to_owned(),
        name: "start_work".to_owned(),
        args: json!({ "kind": kind, "title": "T", "task": "the whole task" }),
    };
    Runtime::new()
        .unwrap()
        .block_on(orchestration::scope(caller(asker), async {
            policy.judge(&call, mode)
        }))
}

fn asks(judged: &Judged) -> bool {
    matches!(judged, Judged::AskAbout(card) if card.contains("the whole task"))
}

#[test]
fn coding_work_always_asks_and_other_work_asks_once_anything_from_outside_was_read() {
    if !in_own_home() {
        return;
    }
    let policy = Policy::default();
    assert!(asks(&judged(&policy, "a", "code", Mode::Auto)));
    assert_eq!(judged(&policy, "a", "superbot", Mode::Auto), Judged::Run);
    assert!(asks(&judged(&policy, "a", "superbot", Mode::Ask)));
    assert!(matches!(
        judged(&policy, "a", "superbot", Mode::Plan),
        Judged::Refuse(_)
    ));
    policy.read_outside();
    assert!(asks(&judged(&policy, "a", "superbot", Mode::Auto)));

    let web = "<outside source=\"the web\">\nx\n</outside>";
    let theirs = "<outside source=\"their computers\">\nx\n</outside>";
    let after = |history: Vec<Message>| {
        policy.begin(&history);
        judged(&policy, "a", "superbot", Mode::Auto)
    };
    // Long ago counts as much as just now.
    let mut long = vec![Message::new(Role::Tool, web)];
    long.extend((0..60).map(|_| Message::new(Role::User, "more")));
    assert!(asks(&after(long)));
    assert!(asks(&after(vec![Message::new(
        Role::Tool,
        format!("error: {web}")
    )])));
    assert!(asks(&after(vec![Message::new(
        Role::User,
        "<compacted_history>\ns"
    )])));
    let report = Message::context(theirs, ContextSource::Reminder);
    assert!(asks(&after(vec![report])));
    // Their own titles, as find_work lists them.
    assert_eq!(after(vec![Message::new(Role::Tool, theirs)]), Judged::Run);
}

/// Answers by what the last message is: a script of tool calls, then words.
#[derive(Debug)]
pub(super) struct Script {
    calls: Vec<(&'static str, Value)>,
    then: Result<&'static str, &'static str>,
    hang: bool,
}

#[async_trait]
impl Provider for Script {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        if self.hang {
            return Ok(Box::pin(stream::pending().boxed()));
        }
        let done = request
            .messages
            .iter()
            .filter(|m| m.role == Role::Tool)
            .count();
        let event = match self.calls.get(done) {
            Some((name, args)) => ChatEvent::ToolCall(ToolCall {
                id: format!("call-{done}"),
                name: (*name).to_owned(),
                args: args.clone(),
            }),
            None => match self.then {
                Ok(text) => ChatEvent::Text(text.to_owned()),
                Err(why) => return Err(ProviderError::Failed(why.to_owned())),
            },
        };
        Ok(Box::pin(stream::iter([Ok(event), Ok(ChatEvent::Done)])))
    }
}

pub(super) fn means(script: Script) -> Means {
    let model: Arc<dyn Provider> = Arc::new(script);
    let judge = model.clone();
    Means {
        make: Arc::new(move |order, folder, access| {
            Ok(crate::chat::setup::build_agent(
                model.clone(),
                &order.model,
                folder,
                Vec::new(),
                None,
                Some(access),
            ))
        }),
        held: Some(true),
        judge: Some(judge),
    }
}

pub(super) fn says(then: Result<&'static str, &'static str>) -> Script {
    Script {
        calls: Vec::new(),
        then,
        hang: false,
    }
}

pub(super) struct Window {
    pub(super) app: Arc<App>,
    heard: UnboundedReceiver<AppUpdate>,
    _runtime: Arc<Runtime>,
}

pub(super) fn window() -> Window {
    let (updates, heard) = tokio::sync::mpsc::unbounded_channel();
    let runtime = Arc::new(Runtime::new().unwrap());
    let app = App::new(runtime.clone(), project("here"), updates).unwrap();
    for id in ["first", "second"] {
        let origin = Origin {
            by: By::SuperbotHere,
            bot: true,
            ..Origin::default()
        };
        thread(id, &super::folder(), "demo", origin);
    }
    Window {
        app,
        heard,
        _runtime: runtime,
    }
}

pub(super) fn work(asker: &str, kind: &str, task: &str) -> Work {
    let args = json!({ "kind": kind, "title": task, "task": task });
    let mut choices = Choices::now();
    choices.usual = Some(("openai".to_owned(), "none".to_owned()));
    hand::resolve(&args, &Hand::default(), &choices, asker)
        .unwrap()
        .work
}

pub(super) fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let began = Instant::now();
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(began.elapsed() < Duration::from_secs(40), "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// What a conversation was told came back.
pub(super) fn told(asker: &str) -> Vec<String> {
    store::load(asker).map_or_else(Vec::new, |saved| {
        saved
            .history
            .iter()
            .filter(|m| {
                m.context == Some(ContextSource::Reminder) && m.text.starts_with("<outside")
            })
            .map(|m| m.text.clone())
            .collect()
    })
}

pub(super) fn handed() -> Option<(String, Handed)> {
    store::list_everywhere()
        .into_iter()
        .find_map(|(_, t)| Some((t.id, t.origin.handed?)))
}

fn rows(app: &App) -> Vec<page::Work> {
    app.runtime().block_on(page::page()).works
}

#[test]
fn work_is_done_with_the_phone_switch_off_and_comes_back_to_the_conversation_that_asked() {
    if !in_own_home() {
        return;
    }
    crate::work::turn(false).unwrap();
    let mut window = window();
    local::launch(
        &window.app,
        work("second", "superbot", "Sum it up"),
        means(says(Ok("It is 42."))),
    )
    .unwrap();
    let news = until("the report", || told("second").pop());
    assert!(
        news.starts_with("<outside source=\"their computers\">"),
        "{news}"
    );
    assert!(
        news.contains("is finished") && news.contains("It is 42."),
        "{news}"
    );
    assert!(told("first").is_empty());
    let (id, stands) = until("noted", || handed().filter(|h| h.1.report.is_none()));
    assert_eq!((stands.stands, stands.fresh), (Stands::Done, true));
    let row = until("the row", || {
        rows(&window.app).into_iter().find(|w| w.id == id)
    });
    assert_eq!((row.state, row.from, row.fresh), ("done", "here", true));
    assert_eq!(row.said.as_deref(), Some("It is 42."));
    page::settle(&id).unwrap();
    assert!(!rows(&window.app).iter().any(|w| w.fresh));
    while let Ok(update) = window.heard.try_recv() {
        assert!(
            !matches!(update, AppUpdate::Show(_)),
            "the window was taken away"
        );
    }
    // Reopened, it is a line from their computers and never something they said.
    let chat = window.app.open_saved("second").unwrap();
    let items = crate::chat::items::from_history(&store::load("second").unwrap().history);
    assert!(items.iter().any(
        |i| matches!(i, crate::chat::items::Item::Notice(n) if n.starts_with("From your computers"))
    ));
    assert!(
        !items
            .iter()
            .any(|i| matches!(i, crate::chat::items::Item::User(t) if t.contains("outside")))
    );
    assert!(
        chat.items()
            .iter()
            .all(|i| !matches!(i, crate::chat::items::Item::User(t) if t.contains("outside")))
    );
}

#[test]
fn a_failure_is_said_to_be_one_and_so_is_a_project_it_needs() {
    if !in_own_home() {
        return;
    }
    let window = window();
    local::launch(
        &window.app,
        work("first", "superbot", "Break"),
        means(says(Err("boom"))),
    )
    .unwrap();
    let news = until("the failure", || told("first").pop());
    assert!(
        news.contains("did not work") && news.contains("boom"),
        "{news}"
    );
    let mut needs = says(Ok("Stopping."));
    needs.calls = vec![("needs_project", json!({ "why": "it is the shop's code" }))];
    local::launch(
        &window.app,
        work("second", "superbot", "Look"),
        means(needs),
    )
    .unwrap();
    let news = until("needs a project", || told("second").pop());
    assert!(
        news.contains("needs a project") && news.contains("shop's code"),
        "{news}"
    );
}

#[test]
fn a_question_waits_under_needs_you_with_the_whole_command_and_can_be_answered_and_stopped() {
    if !in_own_home() {
        return;
    }
    let shop = project("shop");
    let home = vivianne_ai::paths::viv_home().unwrap().join("agent");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("settings.json"), r#"{ "startMode": "ask" }"#).unwrap();
    let window = window();
    let mut plan = work("first", "code", "In shop, write the file");
    let id = Choices::now()
        .projects
        .into_iter()
        .find(|(f, _)| f.name == "shop")
        .unwrap()
        .0
        .id;
    plan.order.project = Some(id);
    let mut asks = says(Ok("Written."));
    asks.calls = vec![("shell", json!({ "command": "echo made > made.txt" }))];
    // No sandbox in a test: the command runs as it would where none is to be had.
    let mut means_of_it = means(asks);
    means_of_it.held = Some(false);
    local::launch(&window.app, plan, means_of_it).unwrap();
    let row = until("the question", || {
        rows(&window.app)
            .into_iter()
            .find(|w| w.state == "needsYou")
    });
    assert_eq!(row.ask.as_ref().unwrap().detail, "echo made > made.txt");
    assert_eq!(row.project.as_deref(), Some("shop"));
    let news = until("told it waits", || told("first").pop());
    assert!(news.contains("needs them"), "{news}");
    page::answer(&row.id, &row.ask.unwrap().id, "allow").unwrap();
    until("done", || handed().filter(|h| h.1.stands == Stands::Done));
    assert!(shop.join("made.txt").exists());

    let mut hangs = says(Ok("never"));
    hangs.hang = true;
    local::launch(
        &window.app,
        work("second", "superbot", "Wait"),
        means(hangs),
    )
    .unwrap();
    let running = until("running", || {
        rows(&window.app).into_iter().find(|w| w.state == "running")
    });
    until("stoppable", || {
        window.app.thread(&running.id).filter(|c| c.is_running())
    });
    page::stop(&running.id).unwrap();
    let row = until("stopped", || {
        rows(&window.app)
            .into_iter()
            .find(|w| w.id == running.id && w.state == "stopped")
    });
    assert!(!row.fresh);
}

#[test]
fn work_whose_project_is_not_clear_starts_nothing_and_asks_which() {
    if !in_own_home() {
        return;
    }
    project("shop");
    project("blog");
    let window = window();
    local::launch(
        &window.app,
        work("first", "code", "Fix the header"),
        means(says(Ok("no idea"))),
    )
    .unwrap();
    let news = until("asked which", || told("first").pop());
    assert!(
        news.contains("not clear which project") && news.contains("shop"),
        "{news}"
    );
    assert!(handed().is_none());
}

#[test]
fn work_the_app_closed_on_is_said_to_have_not_finished() {
    if !in_own_home() {
        return;
    }
    let window = window();
    let folder = project("shop");
    let origin = Origin {
        handed: Some(Handed {
            asker: "second".to_owned(),
            ..Handed::default()
        }),
        ..Origin::default()
    };
    thread("cut", &folder, "demo", origin);
    local::recover(&window.app);
    let news = until("told", || told("second").pop());
    assert!(news.contains("did not finish"), "{news}");
    let (_, after) = until("noted", || handed().filter(|h| h.1.report.is_none()));
    assert_eq!(after.stands, Stands::Failed);
}

#[test]
fn what_runs_is_what_the_card_showed_even_if_the_pickers_moved_while_it_was_open() {
    if !in_own_home() {
        return;
    }
    let window = window();
    *hand::MEANS.lock().unwrap() = Some(means(says(Ok("Done it."))));
    let mut calls = says(Ok("Handed over."));
    calls.calls = vec![(
        "start_work",
        json!({ "kind": "code", "title": "T", "task": "Fix it", "project": "shop" }),
    )];
    project("shop");
    let agent = crate::chat::setup::build_agent(
        Arc::new(calls),
        "bot",
        &super::folder(),
        Vec::new(),
        None,
        None,
    );
    let runtime = window.app.runtime();
    let mut session = crate::chat::session::Session::new(agent, runtime.clone(), super::folder());
    session.set_mode(Mode::Auto);
    let saved = store::load("first").unwrap();
    session.restore(saved.id, saved.history);
    let mut run = session
        .send("fix it in shop".to_owned(), Thinking::default())
        .unwrap();
    let (id, card) = runtime.block_on(async {
        loop {
            let event = run.events.recv().await.expect("it asks");
            if let vivianne_runtime::AgentEvent::Approval { id, title } = event {
                break (id, title);
            }
        }
    });
    assert!(
        card.contains("Project: shop") && card.contains("Fix it"),
        "{card}"
    );
    project("blog");
    let choices = Choices::now();
    let blog = choices
        .projects
        .iter()
        .find(|(f, _)| f.name == "blog")
        .unwrap();
    page::set_hand("first", &json!({ "project": blog.0.id }).to_string()).unwrap();
    session.answer(&id, true);
    runtime.block_on(async { while run.events.recv().await.is_some() {} });
    let (thread_id, _) = until("work", || handed().filter(|h| h.1.stands == Stands::Done));
    let folder = store::whereabouts(&thread_id).unwrap().0;
    assert!(folder.ends_with("shop"), "{folder}");
}
