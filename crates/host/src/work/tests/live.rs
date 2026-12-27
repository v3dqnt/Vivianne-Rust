//! A phone's job shows on this computer while it runs, not only once it is over.

use std::sync::Mutex;

use vivianne_runtime::origin::By;
use vivianne_runtime::store;

use super::*;

/// What the window showed while the model was being asked.
type Seen = Arc<Mutex<Vec<(String, bool, String)>>>;

struct Looks {
    app: Arc<crate::app::App>,
    seen: Seen,
    page: Seen,
    fails: bool,
    /// The person stops it from their phone while the model is at work.
    stops: Option<Service>,
}

impl std::fmt::Debug for Looks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Looks")
    }
}

#[async_trait]
impl Provider for Looks {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, _: &ChatRequest) -> Result<EventStream, ProviderError> {
        let works = crate::superbot::page::page().await.works;
        self.page.lock().unwrap().extend(
            works
                .iter()
                .map(|w| (w.title.clone(), w.state == "running", w.from.to_owned())),
        );
        let app = self.app.clone();
        let (rows, also) = tokio::task::spawn_blocking(move || {
            let side = app.sidebar();
            let listed = |id: &str| side.open.iter().chain(&side.saved).any(|r| r.id == id);
            let also = side.phone.iter().any(|r| listed(&r.id));
            (side.phone, also)
        })
        .await
        .unwrap();
        assert!(!also, "listed twice");
        self.seen.lock().unwrap().extend(
            rows.iter()
                .map(|r| (r.title.clone(), r.running, r.standing.to_owned())),
        );
        if let Some(service) = &self.stops {
            service.0.lock().unwrap().cancel = true;
            return Ok(Box::pin(stream::pending()));
        }
        if self.fails {
            return Err(ProviderError::Failed("no".to_owned()));
        }
        let done = [Ok(ChatEvent::Text("Done.".to_owned())), Ok(ChatEvent::Done)];
        Ok(Box::pin(stream::iter(done)))
    }
}

/// Does `more` of an order in the window's own folder or `project`, looking while the model is asked.
fn sent(more: &Value, fails: bool) {
    ran(more, fails, false);
}

fn ran(more: &Value, fails: bool, stopped: bool) {
    let shop = home().unwrap().join("shop");
    let project = home().unwrap().join("project");
    std::fs::create_dir_all(&shop).unwrap();
    std::fs::create_dir_all(&project).unwrap();
    vivianne_runtime::projects::add_folder(&shop).unwrap();
    let (updates, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let runtime = Arc::new(Runtime::new().unwrap());
    let app = crate::app::App::new(runtime, project, updates).unwrap();
    let mut text = json!({
        "id": "j1", "chat": "chat-1", "title": "Make the report", "text": "Make the report", "seat": "openai",
        "model": "gpt-test", "files": [], "at": now(),
    });
    for (k, v) in more.as_object().unwrap() {
        text[k] = v.clone();
    }
    if text["worker"] == "me" {
        let me = id().unwrap();
        text["project"] = super::offer::projects(&me)
            .iter()
            .find(|(_, path)| path == &shop)
            .map(|(folder, _)| folder.id.clone())
            .unwrap()
            .into();
        text["worker"] = me.into();
    }
    let text = text.to_string();
    let service = Service::default();
    service.0.lock().unwrap().jobs.push_back(
        json!({ "mac": sign("p", 7, &vivianne_projects::jobs::order_words(&text)), "order": text }),
    );
    let (seen, page) = (Seen::default(), Seen::default());
    let model = Looks {
        app: app.clone(),
        seen: seen.clone(),
        page: page.clone(),
        fails,
        stops: stopped.then(|| service.clone()),
    };
    HELD.store(true, std::sync::atomic::Ordering::Relaxed);
    work_with(&service, 1, Arc::new(model), Some(app.clone()));
    let ends = service.0.lock().unwrap().ends.clone();
    let ended = match (fails, stopped) {
        (true, _) => "failed",
        (_, true) => "cancelled",
        _ => "done",
    };
    assert_eq!(ends[0]["status"], ended, "{ends:?}");

    let title = "Make the report".to_owned();
    assert_eq!(
        seen.lock().unwrap().first(),
        Some(&(title.clone(), true, "working".to_owned()))
    );
    assert_eq!(
        page.lock().unwrap().first(),
        Some(&(title, true, "phone".to_owned()))
    );
    let rows = app.sidebar().phone;
    let after = if fails { "needsYou" } else { "idle" };
    assert_eq!(
        (rows.len(), rows[0].running, rows[0].standing),
        (1, false, after)
    );
    let (_, origin) = store::whereabouts(&rows[0].id).unwrap();
    assert_eq!(
        (origin.by, origin.job.as_deref(), origin.failed),
        (By::SuperbotPhone, Some("j1"), fails)
    );
    // Told when it was opened, when it started and when it ended.
    assert!(std::iter::from_fn(|| heard.try_recv().ok()).count() >= 3);
    let said = store::load(&rows[0].id).unwrap().history;
    assert!(
        said.iter()
            .any(|m| m.role == Role::User && m.text.contains("Make the report"))
    );
}

#[test]
fn a_task_apart_is_listed_as_working_while_it_runs_and_as_done_after() {
    if in_own_home() {
        sent(&json!({ "kind": "superbot" }), false);
    }
}

#[test]
fn one_that_fails_stays_listed_and_waits_for_the_person() {
    if in_own_home() {
        sent(&json!({ "kind": "superbot" }), true);
    }
}

#[test]
fn code_in_another_project_than_the_windows_shows_while_it_runs() {
    if in_own_home() {
        sent(&json!({ "kind": "code", "worker": "me" }), false);
    }
}

#[test]
fn a_message_with_no_kind_and_no_project_shows_too() {
    if in_own_home() {
        sent(&json!({}), false);
    }
}

#[test]
fn one_stopped_from_the_phone_stays_listed_and_is_no_longer_working() {
    if in_own_home() {
        ran(&json!({ "kind": "superbot" }), false, true);
    }
}
