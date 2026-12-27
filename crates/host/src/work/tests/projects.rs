//! Jobs in a project, newer parts of an order, and phones not yet allowed.

use super::*;

#[test]
fn a_job_in_a_project_is_a_conversation_of_that_project_and_never_done_anywhere_else() {
    use vivianne_runtime::origin::By;
    use vivianne_runtime::store;
    if !in_own_home() {
        return;
    }
    let project = home().unwrap().join("shop");
    std::fs::create_dir_all(&project).unwrap();
    vivianne_runtime::projects::add_folder(&project).unwrap();
    let me = id().unwrap();
    let id_of = super::offer::projects(&me)[0].0.id.clone();
    let going = |id: &str, project: &str| {
        let text = json!({
            "id": id, "chat": id, "worker": me, "project": project, "title": "Reset link", "thinking": "high",
            "text": "Go on", "seat": "openai", "model": "gpt-asked", "earlier": "", "at": now(), "files": [],
        })
        .to_string();
        json!({ "mac": sign("p", 7, &vivianne_projects::jobs::order_words(&text)), "order": text })
    };
    let service = Service::default();
    service
        .0
        .lock()
        .unwrap()
        .jobs
        .extend([going("j1", &id_of), going("j2", "0000")]);
    work_with(&service, 2, Arc::new(Echoes), None);
    let kept = service.0.lock().unwrap();
    assert_eq!(kept.ends[0]["status"], "done", "{:?}", kept.ends);
    assert_eq!(
        kept.ends[1]["error"],
        "That project is not on this computer any more."
    );
    let all = store::list_everywhere();
    assert_eq!(all.len(), 1);
    let saved = store::load(&all[0].1.id).unwrap();
    assert_eq!(std::path::Path::new(&saved.workspace), project);
    assert_eq!(
        (saved.title.as_str(), saved.origin.by),
        ("Reset link", By::SuperbotPhone)
    );
    assert_eq!(saved.origin.job.as_deref(), Some("j1"));
    assert_eq!(saved.history.last().unwrap().text, "gpt-asked heard: Go on");
}

#[test]
fn newer_parts_are_said_only_to_a_service_that_reads_them_and_dropped_when_it_is_put_back() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    service.0.lock().unwrap().newer = true;
    let runtime = Arc::new(Runtime::new().unwrap());
    let mut setup = Setup::new(runtime.clone(), false);
    setup.seats = Some(Vec::new());
    let watched = service.clone();
    // Once it has said what it knows, the service is put back; a few calls later the worker is ended.
    setup.go_on = Box::new(move || {
        let mut kept = watched.0.lock().unwrap();
        kept.back = kept.back || kept.said.iter().any(|s| !s.is_null());
        kept.said.len() < 4
    });
    let client = Client::new(service.clone(), Some("t".to_owned()));
    runtime
        .block_on(async { tokio::time::timeout(Duration::from_secs(60), run(client, setup)).await })
        .expect("it ended")
        .unwrap();
    let said = &service.0.lock().unwrap().said;
    // Without them first, then with them, and without them once they were refused.
    let with: Vec<bool> = said.iter().map(|s| !s.is_null()).collect();
    assert!(
        !with[0] && with.contains(&true) && with.last() == Some(&false),
        "{said:?}"
    );
}

#[test]
fn work_from_a_new_phone_waits_and_starts_once_it_is_allowed_on_the_computer() {
    if !in_own_home() {
        return;
    }
    let service = Service::default();
    {
        let mut kept = service.0.lock().unwrap();
        kept.jobs.push_back(order("job-1", None, b"x"));
        kept.parts
            .insert("/v1/jobs/job-1/parts/in/0/0".to_owned(), b"x".to_vec());
        kept.say.insert("q1".to_owned(), "allow");
    }
    let from_the_computer = service.clone();
    let allowing = std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let noted = from_the_computer
                .0
                .lock()
                .unwrap()
                .events
                .iter()
                .any(|(mark, _)| mark == "note:allow");
            if noted {
                assert!(from_the_computer.0.lock().unwrap().ends.is_empty());
                let waiting = waiting_phones();
                assert_eq!(waiting.len(), 1);
                allow_phone(&waiting[0].0).unwrap();
                return;
            }
        }
    });
    work_as(&service, 1, Arc::new(Copies), None, false);
    allowing.join().unwrap();
    assert_eq!(service.0.lock().unwrap().ends[0]["status"], "done");
}

#[test]
fn an_order_that_names_no_place_starts_nothing_until_it_is_sure_and_then_says_where() {
    use vivianne_runtime::store;
    if !in_own_home() {
        return;
    }
    for name in ["garden", "kitchen"] {
        let project = home().unwrap().join(name);
        std::fs::create_dir_all(&project).unwrap();
        vivianne_runtime::projects::add_folder(&project).unwrap();
    }
    let me = id().unwrap();
    let asking = |id: &str, text: &str| {
        let text = json!({
            "id": id, "chat": id, "worker": me, "find": true, "kind": "code", "text": text,
            "seat": "openai", "model": "gpt-asked", "earlier": "", "at": now(), "files": [],
        })
        .to_string();
        json!({ "mac": sign("p", 7, &vivianne_projects::jobs::order_words(&text)), "order": text })
    };
    let service = Service::default();
    service.0.lock().unwrap().jobs.extend([
        asking("j1", "Go on, make it faster"),
        asking("j2", "Go on, make the kitchen timer faster"),
    ]);
    work_with(&service, 2, Arc::new(Echoes), None);
    let kept = service.0.lock().unwrap();
    assert!(
        kept.ends.iter().all(|e| e["status"] == "done"),
        "{:?}",
        kept.ends
    );
    let told: Vec<&Value> = kept.events.iter().map(|(_, body)| body).collect();
    let spots = told.iter().find_map(|b| b.get("spots")).unwrap();
    assert_eq!(spots.as_array().unwrap().len(), 2, "{spots}");
    assert!(
        told.iter().any(|b| b["text"] == "In kitchen, a new thread"),
        "{told:?}"
    );
    // Only the sure one made a conversation, and in its project.
    let all = store::list_everywhere();
    assert_eq!(all.len(), 1);
    assert!(all[0].0.ends_with("kitchen"), "{}", all[0].0);
    assert!(!home().unwrap().join("jobs/j1").exists());
}

#[test]
fn a_conversation_with_the_superbot_is_never_in_a_project() {
    use vivianne_runtime::store;
    if !in_own_home() {
        return;
    }
    let project = home().unwrap().join("game");
    std::fs::create_dir_all(&project).unwrap();
    // One the phone wrote, synced here before such threads were told apart: it carries a project's folder.
    let from_phone = store::SavedThread {
        id: "phone".to_owned(),
        workspace: project.display().to_string(),
        title: "Trip".to_owned(),
        title_source: "auto".to_owned(),
        provider: "sarvam".to_owned(),
        model: String::new(),
        mode: vivianne_core::Mode::Ask,
        updated_at: store::now(),
        history: vec![vivianne_core::Message::new(Role::User, "Hello".to_owned())],
        parent: None,
        origin: vivianne_runtime::origin::Origin::default(),
    };
    store::save(&from_phone).unwrap();
    // The mark is kept through a save that does not know it, such as one that came from the phone.
    store::change_origin("phone", |origin| origin.bot = true).unwrap();
    store::save(&from_phone).unwrap();
    assert!(store::whereabouts("phone").unwrap().1.bot);
    let (updates, _heard) = tokio::sync::mpsc::unbounded_channel();
    let app =
        crate::app::App::new(Arc::new(Runtime::new().unwrap()), project.clone(), updates).unwrap();
    assert!(app.thread_rows().is_empty() && app.sidebar().saved.is_empty());

    let chat = app.open_saved("phone").unwrap();
    assert_eq!(chat.workspace(), crate::superbot::folder());
    assert!(app.thread_rows().is_empty() && app.sidebar().open.is_empty());
    app.go_to("phone").unwrap();
    assert_eq!(app.workspace(), project);
    let folders = app.folders();
    assert!(
        folders
            .iter()
            .all(|f| !crate::superbot::owns(std::path::Path::new(&f.path)))
    );

    let first = app.open_superbot(None).unwrap();
    assert_eq!(first.workspace(), crate::superbot::folder());
    assert_eq!(
        app.open_superbot(None).unwrap().thread_id(),
        first.thread_id()
    );
    assert!(app.open_superbot(Some(&first.thread_id())).is_ok());
}

#[test]
fn a_test_run_with_the_settings_wrong_speaks_to_no_service() {
    use vivianne_hub_client::{Http, config};
    if !in_own_home() {
        return;
    }
    assert!(vivianne_ai::ai::keychain_store::offline());
    // The mistake that reached a real account: the address was written where nothing reads it.
    let wrong = home().unwrap().parent().unwrap().join("settings.json");
    std::fs::write(
        &wrong,
        json!({ config::SETTING: "http://127.0.0.1:1" }).to_string(),
    )
    .unwrap();
    assert_eq!(config::address().as_deref(), Some(config::DEFAULT_ADDRESS));
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        // Refused before a sign-in is looked for, and before there is anything to send with.
        let why = crate::sync::client().await.err().unwrap();
        assert!(why.contains("test run"), "{why}");
        assert!(config::token(config::DEFAULT_ADDRESS).await.is_err());
    });
    for outside in [
        config::DEFAULT_ADDRESS,
        "https://example.com",
        "http://localhost:1",
    ] {
        assert!(Http::new(outside).is_err(), "{outside}");
    }
    assert!(Http::new("http://127.0.0.1:1").is_ok());
}
