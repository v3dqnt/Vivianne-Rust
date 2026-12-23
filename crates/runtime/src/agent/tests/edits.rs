use super::*;

#[tokio::test]
async fn a_resumed_conversation_is_back_in_the_directory_it_had_moved_to_and_the_model_is_told() {
    let root = std::fs::canonicalize(std::env::temp_dir())
        .expect("tmp")
        .join(format!("viv-resume-cwd-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(root.join("sub")).expect("dirs");
    let toolbox = Toolbox::coding(&root);
    let provider = Scripted::new(vec![vec![ChatEvent::Text("ok".into()), ChatEvent::Done]]);
    let agent = Agent::new(provider.clone(), "m", Some("DIRECTIVE".to_owned()), toolbox);
    let mut history = vec![
        Message::new(Role::User, "go into sub"),
        Message::assistant(
            String::new(),
            vec![ToolCall {
                id: "w".into(),
                name: "working_directory".into(),
                args: json!({ "path": "sub" }),
            }],
        ),
        Message::tool_result("w", "Working directory: x".to_owned()),
        Message::assistant("done".to_owned(), Vec::new()),
        Message::new(Role::User, "now what"),
    ];
    let (tx, _rx) = unbounded_channel();
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    assert!(agent.tools.working_directory().moved());
    let system = provider.seen.lock().unwrap()[0]
        .system
        .clone()
        .unwrap_or_default();
    assert!(
        system.contains("Current working directory:") && system.contains("sub"),
        "{system}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn in_a_jujutsu_repository_the_model_is_told_to_use_jj_and_elsewhere_nothing() {
    for jj in [true, false] {
        let root =
            std::env::temp_dir().join(format!("viv-jj-prompt-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(root.join(".git")).expect("dirs");
        if jj {
            std::fs::create_dir_all(root.join(".jj")).expect("dirs");
        }
        let provider = Scripted::new(vec![vec![ChatEvent::Text("ok".into()), ChatEvent::Done]]);
        let agent = Agent::new(provider.clone(), "m", None, Toolbox::coding(&root));
        let mut history = vec![Message::new(Role::User, "hi")];
        let (tx, _rx) = unbounded_channel();
        agent
            .run(&mut history, &tx, Thinking::default())
            .await
            .expect("runs");
        let system = provider.seen.lock().unwrap()[0]
            .system
            .clone()
            .unwrap_or_default();
        assert_eq!(system.contains("Jujutsu"), jj, "{system}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[tokio::test]
async fn a_file_tools_edit_goes_into_the_edit_history_with_its_message() {
    let base =
        std::env::temp_dir().join(format!("viv-agent-edits-{}", uuid::Uuid::new_v4().simple()));
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).expect("dir");
    let project =
        crate::edits::Project::open_at(&dir, base.join("history"), crate::edits::Limits::default())
            .expect("history");
    let recording = crate::edits::Recording::of(project, dir.clone());
    let write = ChatEvent::ToolCall(ToolCall {
        id: "w".into(),
        name: "write".into(),
        args: json!({ "path": "notes.txt", "content": "one" }),
    });
    let provider = Scripted::new(vec![
        vec![write, ChatEvent::Done],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let mut tools = Toolbox::new(&dir);
    tools.add(Writer(dir.clone()));
    let agent = Agent::new(provider, "m", None, tools).with_edits(recording.clone());
    agent.set_thread("t1");
    let (tx, _rx) = unbounded_channel();
    let mut history = user("add a line");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    let made = recording.project().expect("opens").entries().expect("read");
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].source, crate::edits::Source::Tool);
    let origin = &made[0].origin;
    assert_eq!(
        (origin.thread.as_deref(), origin.prompt.as_deref()),
        (Some("t1"), Some("add a line"))
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn after_the_working_directory_moves_an_edit_is_recorded_where_it_was_made() {
    let base =
        std::env::temp_dir().join(format!("viv-agent-moved-{}", uuid::Uuid::new_v4().simple()));
    let dir = base.join("work");
    std::fs::create_dir_all(dir.join("sub")).expect("dir");
    let dir = std::fs::canonicalize(dir).expect("real");
    let project =
        crate::edits::Project::open_at(&dir, base.join("history"), crate::edits::Limits::default())
            .expect("history");
    let recording = crate::edits::Recording::of(project, dir.clone());
    let call = |id: &str, name: &str, args: Value| {
        ChatEvent::ToolCall(ToolCall {
            id: id.into(),
            name: name.into(),
            args,
        })
    };
    let provider = Scripted::new(vec![
        vec![
            call("m", "working_directory", json!({ "path": "sub" })),
            ChatEvent::Done,
        ],
        vec![
            call(
                "w",
                "write",
                json!({ "path": "notes.txt", "content": "one" }),
            ),
            ChatEvent::Done,
        ],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let mut tools = Toolbox::new(&dir);
    tools.add(vivianne_tools::workdir::WorkingDirectoryTool::new(
        tools.working_directory().clone(),
    ));
    tools.add(Writer(dir.clone()));
    let agent = Agent::new(provider, "m", None, tools).with_edits(recording.clone());
    let (tx, _rx) = unbounded_channel();
    let mut history = user("add a line");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    let made = recording.project().expect("opens").entries().expect("read");
    let said: Vec<_> = made.iter().map(|e| (e.path.as_str(), e.source)).collect();
    assert_eq!(said, [("sub/notes.txt", crate::edits::Source::Tool)]);
    let _ = std::fs::remove_dir_all(&base);
}

#[tokio::test]
async fn a_run_that_edits_a_file_with_a_tool_is_recorded_with_its_before_and_after() {
    let dir = std::env::temp_dir().join(format!(
        "viv-agent-changes-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(
        dir.join("notes.txt"),
        "one
two
",
    )
    .expect("seed");
    let write = ChatEvent::ToolCall(ToolCall {
        id: "w".into(),
        name: "write".into(),
        args: json!({ "path": "notes.txt", "content": "one
two
three
" }),
    });
    let provider = Scripted::new(vec![
        vec![write, ChatEvent::Done],
        vec![ChatEvent::Text("ok".into()), ChatEvent::Done],
    ]);
    let mut tools = Toolbox::new(&dir);
    tools.add(Writer(dir.clone()));
    let recorder = Arc::new(
        crate::changes::Recorder::new(&dir, crate::changes::Limits::default()).expect("recorder"),
    );
    let agent = Agent::new(provider, "m", None, tools).with_changes(recorder.clone());
    let (tx, _rx) = unbounded_channel();
    let mut history = user("add a line");
    agent
        .run(&mut history, &tx, Thinking::default())
        .await
        .expect("runs");
    let summary = recorder.latest().await.expect("the run changed a file");
    assert_eq!(
        (summary.turn, summary.total, summary.added, summary.deleted),
        (1, 1, 1, 0)
    );
    assert_eq!(summary.files[0].display, "notes.txt");
    let crate::changes::FileDiff::Text { hunks, .. } =
        recorder.diff(1, 0).await.expect("reads").expect("a diff")
    else {
        panic!("text")
    };
    assert!(hunks[0].lines.contains(&"+three".to_owned()));
    let _ = std::fs::remove_dir_all(&dir);
}
