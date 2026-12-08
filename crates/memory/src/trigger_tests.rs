//! When memory is written without being asked, what a run is told from it, and the faults found in both. No model is
//! called and no key is looked for: `auth` is always `None`. Every store is a temporary folder.

use serde_json::json;
use vivianne_ai::events::Events;
use vivianne_ai::host::ModelRef;
use vivianne_core::{Message, ToolCall};
use vivianne_tools::Toolbox;

use crate::capture;
use crate::{MemoryEntry, enable, remember, status, store};

fn folder() -> String {
    let dir = std::env::temp_dir().join(format!("viv-memory-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("a temp folder");
    dir.to_string_lossy().into_owned()
}

async fn on() -> String {
    let root = folder();
    enable(&root).await.expect("memory on");
    root
}

async fn notes(root: &str) -> Vec<String> {
    store::recent_by_kind(root, "auto", 50)
        .await
        .expect("read")
        .into_iter()
        .map(|e| e.text)
        .collect()
}

fn answered(text: &str) -> Vec<Message> {
    vec![Message::assistant(text, vec![])]
}

fn entry(kind: &str, text: &str, created_at: u64) -> MemoryEntry {
    MemoryEntry {
        id: uuid::Uuid::new_v4().to_string(),
        key: kind.to_owned(),
        text: text.to_owned(),
        kind: kind.to_owned(),
        session_id: None,
        created_at,
        confidence: 1.0,
        access_count: 0,
        last_accessed_at: 0,
        embedding_model: None,
        user_wide: false,
    }
}

#[tokio::test]
async fn a_turn_that_only_answered_still_leaves_a_note() {
    let root = on().await;
    capture::capture_turn(
        &root,
        None,
        "which parser do we use?",
        &answered("The pest parser."),
        None,
    )
    .await;
    assert_eq!(
        notes(&root).await,
        ["Asked: which parser do we use?. Result: The pest parser."]
    );
}

#[tokio::test]
async fn a_turn_that_worked_names_what_it_touched_and_ran() {
    let root = on().await;
    let worked = vec![
        Message::assistant(
            "",
            vec![
                ToolCall {
                    id: "a".into(),
                    name: "edit".into(),
                    args: json!({"path": "a.rs"}),
                },
                ToolCall {
                    id: "b".into(),
                    name: "shell".into(),
                    args: json!({"command": "cargo test"}),
                },
            ],
        ),
        Message::tool_result("a", "ok"),
        Message::assistant("Fixed it.", vec![]),
    ];
    capture::capture_turn(&root, None, "fix the parser", &worked, None).await;
    assert_eq!(
        notes(&root).await,
        ["Asked: fix the parser. Touched: a.rs. Ran: cargo test. Result: Fixed it."]
    );
}

#[tokio::test]
async fn nothing_is_noted_while_memory_is_off() {
    let root = folder();
    capture::capture_turn(&root, None, "hello", &answered("hi"), None).await;
    assert!(notes(&root).await.is_empty());
}

#[tokio::test]
async fn the_tidy_switch_does_not_stop_notes() {
    let root = on().await;
    crate::configure(&root, Some(false))
        .await
        .expect("tidy off");
    capture::capture_turn(&root, None, "hello", &answered("hi"), None).await;
    assert_eq!(notes(&root).await.len(), 1);
}

#[tokio::test]
async fn what_is_condensed_is_noted_with_its_summary() {
    let root = on().await;
    capture::capture_condensed(
        &root,
        None,
        "The user wants pnpm. The build was fixed.",
        None,
    )
    .await;
    let noted = notes(&root).await;
    assert_eq!(
        noted,
        ["Earlier in a long conversation: The user wants pnpm. The build was fixed."]
    );
}

#[tokio::test]
async fn a_request_is_met_with_what_was_noted_about_it_before() {
    let root = on().await;
    capture::capture_turn(
        &root,
        None,
        "how do we release?",
        &answered("We tag, then the pipeline publishes."),
        None,
    )
    .await;
    let told = capture::recall_context(&root, None, &[], "release the new version", None)
        .await
        .expect("something to tell");
    assert!(told.starts_with("<recalled_memory>"), "{told}");
    assert!(told.contains("the pipeline publishes"), "{told}");
    assert!(told.len() <= 1_400, "it stays small: {}", told.len());
}

#[tokio::test]
async fn a_conversation_is_not_told_its_own_notes_or_what_it_already_has() {
    let root = on().await;
    capture::capture_turn(
        &root,
        Some("here"),
        "how do we release?",
        &answered("By tagging."),
        None,
    )
    .await;
    assert_eq!(
        capture::recall_context(&root, Some("here"), &[], "release", None).await,
        None
    );
    let told = capture::recall_context(&root, Some("there"), &[], "release", None)
        .await
        .expect("news elsewhere");
    let has = [Message::context(
        told,
        vivianne_core::context::ContextSource::Memory,
    )];
    assert_eq!(
        capture::recall_context(&root, Some("there"), &has, "release", None).await,
        None
    );
    capture::capture_condensed(&root, None, "The user deploys from main.", None).await;
    let summed = [Message::new(
        vivianne_core::Role::User,
        "<compacted_history>\nThe user deploys from main.",
    )];
    let told =
        capture::recall_context(&root, Some("here"), &summed, "deploys from main", None).await;
    assert_eq!(told, None);
}

#[tokio::test]
async fn nothing_is_recalled_for_a_request_while_memory_is_off() {
    let root = folder();
    remember(&root, "releases are tagged", None, None)
        .await
        .expect("saved");
    assert_eq!(
        capture::recall_context(&root, None, &[], "releases", None).await,
        None
    );
}

#[tokio::test]
async fn with_memory_on_the_prompt_says_to_use_it_even_when_nothing_is_saved_yet() {
    let root = on().await;
    let user = folder();
    let block = crate::evolve::core_block_from(&root, &user)
        .await
        .expect("a block");
    assert!(
        block.contains("recall") && block.contains("remember"),
        "{block}"
    );
    // It rides on every request, so it is held small.
    assert!(block.len() <= 330, "{} bytes: {block}", block.len());
}

#[tokio::test]
async fn the_prompt_carries_what_is_known_about_the_person_from_their_own_store() {
    let root = on().await;
    let user = folder();
    store::insert_entry(
        &user,
        &entry("instruction", "Always answer in British English.", 1),
    )
    .await
    .expect("saved");
    let dir = store::memory_dir(&user);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("persona.md"), "- Prefers short answers").expect("profile");
    let block = crate::evolve::core_block_from(&root, &user)
        .await
        .expect("a block");
    assert!(
        block.contains("British English") && block.contains("Prefers short answers"),
        "{block}"
    );
}

#[tokio::test]
async fn forgetting_takes_the_words_literally() {
    let root = on().await;
    store::insert_entry(&root, &entry("episodic", "the build is green", 1))
        .await
        .expect("saved");
    store::insert_entry(&root, &entry("episodic", "coverage is 90% now", 2))
        .await
        .expect("saved");
    crate::forget(&root, "%").await.expect("forgot");
    let left: Vec<String> = store::all_entries(&root)
        .await
        .expect("read")
        .into_iter()
        .map(|e| e.text)
        .collect();
    assert_eq!(left, ["the build is green"]);
}

#[tokio::test]
async fn one_memory_can_be_forgotten_by_its_id_and_a_short_id_is_refused() {
    let root = on().await;
    let first = remember(&root, "the database is postgres", None, None)
        .await
        .expect("saved");
    remember(&root, "the queue is redis", None, None)
        .await
        .expect("saved");
    assert!(crate::forget_id(&root, "a").await.is_err());
    assert_eq!(
        crate::forget_id(&root, &first.id[..8])
            .await
            .expect("forgot"),
        "the database is postgres"
    );
    let left = store::all_entries(&root).await.expect("read");
    assert_eq!(left.len(), 1);
    assert_eq!(status(&root).await.entry_count, 1);
}

#[tokio::test]
async fn saving_under_the_same_name_replaces_the_older_one() {
    let root = on().await;
    remember(&root, "the port is 3000", Some("port".into()), None)
        .await
        .expect("saved");
    remember(&root, "the port is 4000", Some("port".into()), None)
        .await
        .expect("saved");
    let live: Vec<String> = store::recent_by_kind(&root, "fact", 9)
        .await
        .expect("read")
        .into_iter()
        .map(|e| e.text)
        .collect();
    assert_eq!(live, ["the port is 4000"]);
}

#[test]
fn what_the_person_asked_to_be_remembered_is_never_archived() {
    let long_ago = 1_000;
    assert!(!crate::sleep::should_archive(
        &entry("fact", "x", long_ago),
        crate::now_ms()
    ));
    assert!(crate::sleep::should_archive(
        &entry("auto", "x", long_ago),
        crate::now_ms()
    ));
}

#[tokio::test]
async fn the_count_includes_what_only_the_database_holds() {
    let root = on().await;
    remember(&root, "one", None, None).await.expect("saved");
    store::insert_entry(&root, &entry("episodic", "two", 2))
        .await
        .expect("saved");
    assert_eq!(status(&root).await.entry_count, 2);
}

#[tokio::test]
async fn a_keyword_hit_keeps_how_often_it_was_used() {
    let root = on().await;
    let saved = remember(&root, "the linter is biome", None, None)
        .await
        .expect("saved");
    store::touch_entry(&root, &saved.id).await.expect("used");
    let hits = store::search_fts(&root, "linter", 5).await.expect("search");
    assert_eq!(hits[0].access_count, 1);
    assert!(hits[0].last_accessed_at > 0);
}

#[test]
fn a_year_far_out_of_range_is_not_a_date() {
    assert_eq!(crate::parse_as_of("300000000-06"), None);
}

#[test]
fn what_the_reranker_kept_is_all_kept() {
    let ordered = vec![
        entry("fact", "a", 1),
        entry("fact", "b", 2),
        entry("fact", "c", 3),
    ];
    assert_eq!(crate::rerank::rerank_and_gate(ordered, 8).len(), 3);
}

#[tokio::test]
async fn the_tools_say_so_when_memory_is_off() {
    let root = folder();
    let mut toolbox = Toolbox::new(std::path::Path::new(&root));
    crate::agent::add_tools(&mut toolbox, &root, &Events::new(), ModelRef::default());
    for (name, args) in [
        ("remember", json!({"text": "x"})),
        ("recall", json!({"query": "x"})),
    ] {
        let result = toolbox.execute(name, &args).await.expect("offered");
        assert!(
            result.is_error && result.content.contains("Memory is off"),
            "{name}: {}",
            result.content
        );
    }
    assert!(store::all_entries(&root).await.expect("read").is_empty());
}

#[tokio::test]
async fn the_tools_work_where_there_is_no_sign_in() {
    let root = on().await;
    let mut toolbox = Toolbox::new(std::path::Path::new(&root));
    crate::agent::add_tools(&mut toolbox, &root, &Events::new(), ModelRef::default());
    let saved = toolbox
        .execute(
            "remember",
            &json!({"kind": "fact", "scope": "project", "text": "the port is 4000"}),
        )
        .await
        .expect("offered");
    assert!(!saved.is_error, "{}", saved.content);
    // A write that breaks a rule is refused with the rule, and saves nothing.
    let refused = toolbox
        .execute("remember", &json!({"text": "the port is 4000"}))
        .await
        .expect("offered");
    assert!(
        refused.is_error && refused.content.contains("kind is required"),
        "{}",
        refused.content
    );
    assert_eq!(store::all_entries(&root).await.expect("read").len(), 1);
    let found = toolbox
        .execute("recall", &json!({"query": "which port"}))
        .await
        .expect("offered");
    assert!(
        found.content.contains("the port is 4000 (id "),
        "{}",
        found.content
    );
}

#[test]
fn a_model_can_forget_one_memory() {
    let mut toolbox = Toolbox::new(std::path::Path::new("."));
    crate::agent::add_tools(&mut toolbox, "/p", &Events::new(), ModelRef::default());
    let names: Vec<String> = toolbox.definitions().into_iter().map(|d| d.name).collect();
    assert_eq!(names, ["remember", "recall", "reflect", "forget"]);
}

#[tokio::test]
async fn a_topic_the_person_names_is_fetched_whatever_it_is_and_says_so_when_there_is_nothing() {
    let root = on().await;
    // A saved fact, which an automatic recall leaves out because the core block carries it, is what they asked for.
    crate::remember(&root, "the release branch is main", None, None)
        .await
        .expect("saved");
    let found = crate::capture::recall_topic(&root, "release branch", None)
        .await
        .expect("memory is on");
    assert!(
        found.starts_with("<recalled_memory topic=\"release branch\">")
            && found.contains("the release branch is main"),
        "{found}"
    );
    let nothing = crate::capture::recall_topic(&root, "zebra crossing", None)
        .await
        .expect("memory is on");
    assert!(
        nothing.contains("Memory holds nothing on this."),
        "{nothing}"
    );
    // A quote in the topic cannot break out of the tag.
    let quoted = crate::capture::recall_topic(&root, "a\"b", None)
        .await
        .unwrap();
    assert!(
        quoted.starts_with("<recalled_memory topic=\"a'b\">"),
        "{quoted}"
    );
}

#[tokio::test]
async fn a_topic_is_not_fetched_while_memory_is_off() {
    let root = folder();
    assert!(
        crate::capture::recall_topic(&root, "anything", None)
            .await
            .is_none()
    );
    assert!(
        crate::capture::topic_choices(&root, "anything", None)
            .await
            .is_empty()
    );
}

#[tokio::test]
async fn what_memory_does_is_written_to_the_debug_log_with_what_it_found() {
    let root = on().await;
    let mut toolbox = Toolbox::new(std::path::Path::new(&root));
    crate::agent::add_tools(&mut toolbox, &root, &Events::new(), ModelRef::default());
    toolbox
        .execute(
            "remember",
            &json!({"kind": "fact", "scope": "project", "text": "the quokka port is 4321"}),
        )
        .await
        .expect("offered");
    toolbox
        .execute("recall", &json!({"query": "quokka port"}))
        .await
        .expect("offered");
    toolbox
        .execute("remember", &json!({"text": "no kind given quokka"}))
        .await
        .expect("offered");
    let lines: Vec<String> = vivianne_core::debuglog::entries()
        .into_iter()
        .filter(|e| e.category == "memory")
        .map(|e| e.text)
        .collect();
    let said = |part: &str| lines.iter().any(|l| l.contains(part));
    assert!(
        said("remember: [project fact, 0 hidden] the quokka port is 4321"),
        "{lines:?}"
    );
    assert!(
        said("recall [tool] \"quokka port\" depth=mid words only"),
        "{lines:?}"
    );
    assert!(said("the quokka port is 4321"), "{lines:?}");
    assert!(said("remember refused: kind is required"), "{lines:?}");
}
