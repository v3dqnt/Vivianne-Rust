//! Who started each thread and how it stands, for the rows that list them: the starting mode of new ones, and the pull
//! requests they opened, looked at again while the window is in front.

use std::path::Path;
use std::sync::Mutex;
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use vivianne_core::Mode;
use vivianne_runtime::origin::{By, Origin, Pull, PullState};
use vivianne_runtime::source_control::settings::github_allowed;
use vivianne_runtime::store;

/// How often open pull requests are looked at again.
const PULLS_EVERY: Duration = Duration::from_mins(1);

/// The mode a thread the person, or their Superbot, starts is in: `startMode` of their own settings, Auto when they
/// chose none. A repository's settings are never read for it.
pub(crate) fn start_mode() -> Mode {
    mode_of(&vivianne_ai::host::settings_blocking())
}

pub(crate) fn mode_of(settings: &serde_json::Value) -> Mode {
    match settings["startMode"].as_str() {
        None => Mode::Auto,
        // A word that is none of them was meant to restrict.
        Some(word) => serde_json::from_value(word.into()).unwrap_or(Mode::Ask),
    }
}

/// `by` as the lists name it.
pub(crate) fn who(origin: &Origin) -> &'static str {
    match origin.by {
        By::You => "you",
        By::SuperbotPhone | By::SuperbotHere => "superbot",
        By::Automation => "automation",
    }
}

pub(crate) fn standing(origin: &Origin, running: bool) -> &'static str {
    let merged = origin
        .pull
        .as_ref()
        .is_some_and(|p| p.state == PullState::Merged);
    match (running, origin.failed, merged) {
        (true, ..) => "working",
        (false, true, _) => "needsYou",
        (false, false, true) => "settled",
        (false, false, false) => "idle",
    }
}

/// Marks a thread an automation is about to start, before anything is said in it.
pub(crate) fn automated(id: &str, workspace: &Path, provider: &str, model: &str) {
    let saved = store::SavedThread {
        id: id.to_owned(),
        workspace: workspace.display().to_string(),
        title: String::new(),
        title_source: "auto".to_owned(),
        provider: provider.to_owned(),
        model: model.to_owned(),
        mode: Mode::Ask,
        updated_at: store::now(),
        history: Vec::new(),
        parent: None,
        origin: Origin {
            by: By::Automation,
            ..Origin::default()
        },
    };
    if let Err(why) = store::save(&saved) {
        vivianne_core::debuglog::log("app", why);
    }
}

/// Somebody opened it, so its failure has been seen.
pub(crate) fn seen(id: &str) {
    if store::whereabouts(id).is_some_and(|(_, origin)| origin.failed) {
        change(id, |origin| origin.failed = false);
    }
}

fn change(id: &str, with: impl FnOnce(&mut Origin)) {
    if let Err(why) = store::change_origin(id, with) {
        vivianne_core::debuglog::log("app", why);
    }
}

/// Looks, at most once a minute and off the drawing thread, at the pull requests threads opened and are not over.
pub(crate) fn look_at_pulls(runtime: &tokio::runtime::Runtime) {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    if crate::notify::behind() {
        return;
    }
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    if last.is_some_and(|at| at.elapsed() < PULLS_EVERY) {
        return;
    }
    *last = Some(Instant::now());
    runtime.spawn(refresh());
}

async fn refresh() {
    let linked = tokio::task::spawn_blocking(|| {
        let linked = vivianne_runtime::review::store::opened_by_threads();
        linked
            .into_iter()
            .filter_map(|(id, pull)| {
                let (workspace, origin) = store::whereabouts(&id)?;
                // A merged one stays merged.
                let over = origin
                    .pull
                    .as_ref()
                    .is_some_and(|had| had.number == pull.number && had.state == PullState::Merged);
                let may = github_allowed(Path::new(&workspace)).is_ok();
                (!over && may).then_some((id, workspace, pull))
            })
            .collect::<Vec<_>>()
    })
    .await
    .unwrap_or_default();
    for (id, workspace, pull) in linked.into_iter().take(20) {
        let path = format!("/repos/{}/pulls/{}", pull.repo, pull.number);
        let asked =
            vivianne_tools::git::github::request(None, &workspace, &path, "GET", None, false);
        let Ok(found) = asked.await else {
            continue;
        };
        let state = state_of(&found);
        let number = pull.number;
        let _ = tokio::task::spawn_blocking(move || note(&id, number, state)).await;
    }
}

fn state_of(found: &serde_json::Value) -> PullState {
    match (found["merged"].as_bool(), found["state"].as_str()) {
        (Some(true), _) => PullState::Merged,
        (_, Some("closed")) => PullState::Closed,
        _ => PullState::Open,
    }
}

fn note(id: &str, number: u64, state: PullState) {
    let pull = Some(Pull { number, state });
    if store::whereabouts(id).is_some_and(|(_, origin)| origin.pull != pull) {
        change(id, |origin| origin.pull = pull);
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_new_thread_starts_in_auto_unless_the_person_says_otherwise() {
        assert_eq!(mode_of(&json!({})), Mode::Auto);
        assert_eq!(mode_of(&json!({ "startMode": "ask" })), Mode::Ask);
        assert_eq!(mode_of(&json!({ "startMode": "plan" })), Mode::Plan);
        assert_eq!(mode_of(&json!({ "startMode": "yolo" })), Mode::Ask);
    }

    #[test]
    fn a_row_says_how_its_thread_stands() {
        let mut origin = Origin::default();
        assert_eq!((who(&origin), standing(&origin, false)), ("you", "idle"));
        origin.by = By::SuperbotPhone;
        origin.pull = Some(Pull {
            number: 3,
            state: state_of(&json!({ "merged": true, "state": "closed" })),
        });
        assert_eq!(
            (who(&origin), standing(&origin, false)),
            ("superbot", "settled")
        );
        assert_eq!(standing(&origin, true), "working");
        origin.failed = true;
        assert_eq!(standing(&origin, false), "needsYou");
    }
}
