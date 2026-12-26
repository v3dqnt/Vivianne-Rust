//! The worst-case switch (dev only). Start a debug build with `VIV_WORST_CASE=1` and the places listed in
//! `docs/plans/ui-accessibility.md` ("The switch") show the longest and oddest values the data layer accepts instead of
//! the real ones, so a screen can be flipped between its demo and its worst case. In a release build [`enabled`] is
//! always false and nothing here is reached.
//!
//! The values come from the limits that are real in the app: a 28-character thread title, a 60-character display
//! name, a title with a pasted key in it, a Windows path with no spaces, a name that starts with an emoji, a
//! 600-character error. They are plausible, not random, so a failure points at a rule rather than at luck.

use std::path::PathBuf;

use vivianne_remote::client::View;
use vivianne_remote::protocol::ThreadInfo;
use vivianne_runtime::store::Summary;

/// Whether the switch is on: a debug build with `VIV_WORST_CASE=1`.
#[must_use]
pub fn enabled() -> bool {
    cfg!(debug_assertions) && std::env::var("VIV_WORST_CASE").is_ok_and(|v| v == "1")
}

/// A made-up key in the shape the masker knows. Not a real credential.
pub const FAKE_KEY: &str = "sk-abcdefghij1234567890abcd";

/// `word word word ...` of exactly `chars` characters.
#[must_use]
pub fn words(chars: usize) -> String {
    let mut text: String = "word ".repeat(chars / 5 + 1).chars().take(chars).collect();
    // The length is exact, so a trailing space becomes a letter instead of being trimmed away.
    if text.ends_with(' ') {
        text.pop();
        text.push('x');
    }
    text
}

/// A title at the 28-character cap, one over it, and the long ones people paste.
#[must_use]
pub fn thread_titles() -> Vec<String> {
    vec![
        words(28),
        words(29),
        words(120),
        words(400),
        format!("why does {FAKE_KEY} fail"),
        "\u{1F680} launch plan".to_owned(),
        "e\u{301}tienne's notes".to_owned(),
        String::new(),
        "one".to_owned(),
    ]
}

/// The longest display name the app accepts (60 characters).
#[must_use]
pub fn display_name() -> String {
    "N".repeat(60)
}

/// A name that begins with a family emoji (seven code points, one character), an empty name, a one-letter name.
#[must_use]
pub fn author_names() -> Vec<String> {
    vec![
        "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467} Smith".to_owned(),
        String::new(),
        "x".to_owned(),
        display_name(),
    ]
}

/// A deep Windows path with no space in it, so it cannot wrap.
#[must_use]
pub fn windows_path() -> String {
    format!(
        r"C:\Users\someone\Work\{}\{}\{}",
        "organization-with-a-long-name",
        "monorepo-of-everything-and-more",
        "packages-and-services-and-tools-v2"
    )
}

/// The text of a provider error at 600 characters.
#[must_use]
pub fn error_text() -> String {
    words(600)
}

/// Saved threads of `workspace`, one per worst title, newest first.
#[must_use]
pub fn saved_threads(workspace: &str) -> Vec<(String, Summary)> {
    thread_titles()
        .into_iter()
        .enumerate()
        .map(|(n, title)| {
            let summary = Summary {
                origin: vivianne_runtime::origin::Origin::default(),
                id: format!("worst-{n}"),
                title,
                updated_at: 0,
            };
            (workspace.to_owned(), summary)
        })
        .collect()
}

/// Home's project list: a 60-character name and a long path, a one-letter name, an emoji-first name.
#[must_use]
pub fn projects() -> Vec<(String, PathBuf)> {
    let mut names = author_names();
    names.retain(|name| !name.is_empty());
    names
        .into_iter()
        .map(|name| (name, PathBuf::from(windows_path())))
        .collect()
}

/// The machines as they are, with the longest label and the worst thread titles (an empty list stays empty).
#[must_use]
pub fn machines(views: Vec<View>) -> Vec<View> {
    views
        .into_iter()
        .map(|mut view| {
            view.machine.label = display_name();
            view.threads = thread_titles()
                .into_iter()
                .enumerate()
                .map(|(n, title)| ThreadInfo {
                    id: format!("worst-{n}"),
                    title,
                    workspace: windows_path(),
                    updated_at: 0,
                })
                .collect();
            view
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_the_length_asked_for() {
        for n in [1, 28, 29, 120, 600] {
            assert_eq!(words(n).chars().count(), n, "{n}");
        }
    }

    #[test]
    fn the_worst_values_hit_the_limits_they_are_named_for() {
        let titles = thread_titles();
        assert!(titles.iter().any(|t| t.chars().count() == 28));
        assert!(titles.iter().any(|t| t.chars().count() > 120));
        assert!(titles.iter().any(|t| t.contains(FAKE_KEY)));
        assert_eq!(display_name().chars().count(), 60);
        assert!(!windows_path().contains(' '));
        assert_eq!(error_text().chars().count(), 600);
    }

    #[test]
    fn saved_threads_belong_to_the_workspace_given() {
        let saved = saved_threads("/w");
        assert_eq!(saved.len(), thread_titles().len());
        assert!(saved.iter().all(|(folder, _)| folder == "/w"));
    }

    #[test]
    fn projects_never_have_an_empty_name() {
        assert!(projects().iter().all(|(name, _)| !name.is_empty()));
    }

    #[test]
    fn the_switch_is_off_unless_asked_for() {
        // The test run does not set the variable.
        if std::env::var("VIV_WORST_CASE").is_err() {
            assert!(!enabled());
        }
    }
}
