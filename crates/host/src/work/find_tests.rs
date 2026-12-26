//! Where work is put. Invented projects and conversations in a home of their own.

use std::sync::Mutex;

use async_trait::async_trait;
use futures::stream;
use vivianne_core::Mode;
use vivianne_providers::{EventStream, ProviderError};
use vivianne_runtime::store::SavedThread;

use super::*;
use crate::work::tests::in_own_home;

#[path = "find_cases.rs"]
mod cases;

/// Answers with what it was made with, and keeps what it was asked.
#[derive(Debug, Default)]
struct Says(String, Mutex<Vec<String>>);

#[async_trait]
impl Provider for Says {
    fn id(&self) -> &'static str {
        "openai"
    }

    async fn stream(&self, request: &ChatRequest) -> Result<EventStream, ProviderError> {
        let asked = request.messages[0].text.clone();
        self.1.lock().unwrap().push(asked);
        let events = [Ok(ChatEvent::Text(self.0.clone())), Ok(ChatEvent::Done)];
        Ok(Box::pin(stream::iter(events)))
    }
}

/// A folder of its own for one test, holding the projects it names.
fn projects(names: &[&str]) -> Vec<Place> {
    let under = std::env::temp_dir().join(format!("viv-find-{}", uuid::Uuid::new_v4()));
    names
        .iter()
        .map(|name| {
            let path = under.join(name);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(
                path.join("README.md"),
                format!("# {name}\n\nThe {name} code.\n"),
            )
            .unwrap();
            Place {
                id: format!("id-{name}"),
                name: (*name).to_owned(),
                path,
            }
        })
        .collect()
}

fn keep(place: &Place, title: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    store::save(&SavedThread {
        origin: vivianne_runtime::origin::Origin::default(),
        id: id.clone(),
        workspace: place.path.display().to_string(),
        title: title.to_owned(),
        title_source: "user".to_owned(),
        provider: "openai".to_owned(),
        model: "m".to_owned(),
        mode: Mode::Ask,
        updated_at: store::now(),
        history: vec![
            Message::new(Role::User, title),
            Message::assistant("Done.", vec![]),
        ],
        parent: None,
    })
    .unwrap();
    id
}

async fn found(
    places: &[Place],
    text: &str,
    answer: &str,
    busy: &[String],
) -> (Found, Vec<String>) {
    let judge = Arc::new(Says(answer.to_owned(), Mutex::default()));
    let given: Arc<dyn Provider> = judge.clone();
    let busy = |id: &str| busy.iter().any(|b| b == id);
    let found = find(
        places.to_vec(),
        text,
        "",
        Some((given, "m".to_owned())),
        &busy,
    )
    .await;
    let asked = judge.1.lock().unwrap().clone();
    (found, asked)
}

fn in_project(found: &Found) -> (&str, Option<&str>) {
    match found {
        Found::At {
            project, thread, ..
        } => (project, thread.as_ref().map(|t| t.0.as_str())),
        Found::Unsure(spots) => panic!("unsure: {spots:?}"),
    }
}

#[test]
fn a_name_is_said_only_as_a_word_of_its_own() {
    assert!(says("fix the shop.", "shop"));
    assert!(!says("fix shop-web", "shop"));
    assert!(!says("the workshop", "shop"));
}

#[tokio::test]
async fn a_project_they_named_wins_over_what_the_model_says() {
    if !in_own_home() {
        return;
    }
    let places = projects(&["shop", "shop-web"]);
    let (at, asked) = found(
        &places,
        "fix the cart in shop-web",
        r#"{"project":"p1"}"#,
        &[],
    )
    .await;
    assert_eq!(in_project(&at), ("id-shop-web", None));
    // Nothing to go on with there, so there was nothing to ask.
    assert!(asked.is_empty(), "{asked:?}");
}

#[tokio::test]
async fn a_conversation_is_gone_on_with_only_when_it_is_listed_and_free() {
    if !in_own_home() {
        return;
    }
    let places = projects(&["garden", "kitchen"]);
    let thread = keep(&places[1], "Timer beeps twice");
    let answer = r#"{"project":"p2","thread":"t1"}"#;
    let (at, asked) = found(&places, "the beeping is still there", answer, &[]).await;
    assert_eq!(in_project(&at), ("id-kitchen", Some(thread.as_str())));
    assert!(
        asked[0].contains("t1: in p2: Timer beeps twice"),
        "{asked:?}"
    );

    let busy = [thread];
    let (at, _) = found(&places, "the beeping is still there", answer, &busy).await;
    assert_eq!(in_project(&at), ("id-kitchen", None));
    // A conversation of another project is not taken along.
    let other = r#"{"project":"p1","thread":"t1"}"#;
    let (at, _) = found(&places, "the beeping is still there", other, &[]).await;
    assert_eq!(in_project(&at), ("id-garden", None));
}

#[tokio::test]
async fn a_title_said_in_full_needs_no_question() {
    if !in_own_home() {
        return;
    }
    let places = projects(&["garden", "kitchen"]);
    let thread = keep(&places[0], "Watering schedule");
    let (at, asked) = found(&places, "go on with the watering schedule", "", &[]).await;
    assert_eq!(in_project(&at), ("id-garden", Some(thread.as_str())));
    assert!(asked.is_empty(), "{asked:?}");
}

#[tokio::test]
async fn an_id_that_was_not_listed_and_an_unsure_answer_start_nothing() {
    if !in_own_home() {
        return;
    }
    let places = projects(&["garden", "kitchen", "attic", "cellar"]);
    for answer in [
        r#"{"project":"p9"}"#,
        r#"{"project":"id-kitchen"}"#,
        r#"{"project":"unsure","maybe":["p3","p9","p2"]}"#,
        "kitchen, I think",
    ] {
        let (at, _) = found(&places, "make it faster", answer, &[]).await;
        let Found::Unsure(spots) = at else {
            panic!("{answer} {at:?}")
        };
        assert!((2..=3).contains(&spots.len()), "{spots:?}");
        if answer.contains("maybe") {
            assert_eq!(spots[0]["project"], "id-attic");
            assert_eq!(spots[1]["project"], "id-kitchen");
        }
    }
}

#[tokio::test]
async fn only_their_own_words_name_a_project_and_everyday_words_name_none() {
    if !in_own_home() {
        return;
    }
    let places = projects(&["garden", "kitchen", "app"]);
    let unsure = |found: Found| matches!(found, Found::Unsure(_));
    let none = |_: &str| false;
    // A reply named it, so it is not taken as said.
    let earlier = "Me: what changed?\nYou: The garden tests pass.";
    let at = find(places.clone(), "make it faster", earlier, None, &none).await;
    assert!(unsure(at.clone()), "{at:?}");
    // Their last message named it, and so did the line the phone adds.
    let earlier = "Me: in kitchen, the timer\nYou: Which part of the garden?";
    for (text, earlier, id) in [
        ("the beep", earlier, "id-kitchen"),
        (
            "Fix the beep\n(They named: the garden project)",
            "",
            "id-garden",
        ),
    ] {
        let at = find(places.clone(), text, earlier, None, &none).await;
        assert_eq!(in_project(&at), (id, None));
    }
    let at = find(places.clone(), "fix the login in the app", "", None, &none).await;
    assert!(unsure(at.clone()), "{at:?}");
}

#[tokio::test]
async fn something_new_is_offered_as_a_project_of_its_own_and_nothing_is_made_yet() {
    if !in_own_home() {
        return;
    }
    let places = projects(&["garden", "kitchen"]);
    let under = places[0].path.parent().unwrap().to_owned();
    for answer in [
        r#"{"project":"new","name":"Snake Game"}"#,
        r#"{"project":"unsure","maybe":[]}"#,
    ] {
        let (at, _) = found(&places, "build me a snake game", answer, &[]).await;
        let Found::Unsure(spots) = at else {
            panic!("{answer} {at:?}")
        };
        assert_eq!(spots.len(), 3, "{spots:?}");
        let new = spots[0]["project"].as_str().unwrap();
        assert!(new.starts_with("new-"), "{spots:?}");
        assert!(!under.join(new.trim_start_matches("new-")).exists());
    }
}
