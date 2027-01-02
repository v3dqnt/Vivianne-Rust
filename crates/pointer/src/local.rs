//! Plain commands a person types, turned into steps without a model: "open chrome", "press ctrl+c", "scroll down",
//! "type hello", "click", "wait". Anything else is `None`, and a model has to read the screen.

use crate::step::{Action, Apps, Effect, Step};

/// How far "scroll down" goes when no number is given.
pub const SCROLL: i64 = 600;

/// The steps for a plain command, or `None` if it is not one of them. Commands joined by "then" make several steps, and
/// all of them must be understood.
#[must_use]
pub fn command(text: &str, apps: &dyn Apps) -> Option<Vec<Step>> {
    let parts: Vec<&str> = text.trim().split(" then ").collect();
    if parts.len() > crate::step::MAX_STEPS {
        return None;
    }
    parts
        .into_iter()
        .map(|part| one(part.trim(), apps))
        .collect()
}

fn step(action: Action) -> Step {
    Step {
        action,
        effect: Some(Effect::None),
        x: None,
        y: None,
        w: None,
        h: None,
        text: None,
        dy: None,
        seconds: None,
    }
}

/// The rest of `text` after one of the leading words, if it starts with one (whole word, any case).
fn after<'a>(text: &'a str, words: &[&str]) -> Option<&'a str> {
    let (first, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    words
        .iter()
        .any(|w| first.eq_ignore_ascii_case(w))
        .then_some(rest.trim())
}

fn one(text: &str, apps: &dyn Apps) -> Option<Step> {
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    match words.as_slice() {
        [] => return None,
        ["click"] => return Some(step(Action::Click)),
        ["double", "click"] | ["doubleclick"] => return Some(step(Action::DoubleClick)),
        ["right", "click"] | ["rightclick"] => return Some(step(Action::RightClick)),
        ["wait"] => return Some(step(Action::Wait)),
        _ => {}
    }
    if let Some(rest) = after(text, &["open", "launch", "start"]) {
        let name = rest.strip_suffix(" please").unwrap_or(rest).trim();
        let resolved = apps.resolve(name).filter(|_| !name.is_empty())?;
        return Some(Step {
            text: Some(resolved),
            ..step(Action::Open)
        });
    }
    if let Some(rest) = after(text, &["press", "hit"]) {
        let chord = crate::chord::normalize(rest)?;
        return Some(Step {
            text: Some(chord),
            ..step(Action::Press)
        });
    }
    if let Some(rest) = after(text, &["type", "write"]) {
        let rest = text.get(text.len() - rest.len()..).unwrap_or(rest);
        return (!rest.trim().is_empty()).then(|| Step {
            text: Some(rest.to_owned()),
            ..step(Action::Type)
        });
    }
    if words.first() == Some(&"scroll") {
        let sign = match words.get(1) {
            Some(&"down") => 1,
            Some(&"up") => -1,
            _ => return None,
        };
        let amount = match words.get(2) {
            None => crate::local::SCROLL,
            Some(n) => n.parse::<i64>().ok().filter(|n| (1..=3000).contains(n))?,
        };
        if words.len() > 3 {
            return None;
        }
        return Some(Step {
            dy: Some(sign * amount),
            ..step(Action::Scroll)
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Known;
    impl Apps for Known {
        fn resolve(&self, name: &str) -> Option<String> {
            matches!(
                name.to_lowercase().as_str(),
                "chrome" | "notepad" | "file explorer"
            )
            .then(|| name.to_lowercase())
        }
    }

    fn one(text: &str) -> Step {
        let mut steps = command(text, &Known).unwrap_or_else(|| panic!("not a command: {text}"));
        assert_eq!(steps.len(), 1, "{text}");
        steps.remove(0)
    }

    #[test]
    fn open_names_an_app_that_is_known() {
        let step = one("open Chrome");
        assert_eq!(step.action, Action::Open);
        assert_eq!(step.text.as_deref(), Some("chrome"));
        assert_eq!(
            one("Launch notepad please").text.as_deref(),
            Some("notepad")
        );
        assert!(
            command("open regedit", &Known).is_none(),
            "an unknown app is left to a model, not guessed"
        );
    }

    #[test]
    fn keys_are_normalised() {
        let step = one("press Control+C");
        assert_eq!(
            (step.action, step.text.as_deref()),
            (Action::Press, Some("ctrl+c"))
        );
        assert_eq!(one("hit esc").text.as_deref(), Some("escape"));
        assert!(command("press banana", &Known).is_none());
    }

    #[test]
    fn enter_and_delete_carry_what_they_could_cost() {
        assert_eq!(
            one("press enter").effect,
            Some(Effect::None),
            "the cost is judged from the app, not assumed here"
        );
        assert_eq!(one("press delete").text.as_deref(), Some("delete"));
    }

    #[test]
    fn typing_keeps_the_text_exactly() {
        let step = one("type Hello,  World!");
        assert_eq!(
            (step.action, step.text.as_deref()),
            (Action::Type, Some("Hello,  World!"))
        );
        assert!(command("type", &Known).is_none());
        assert!(command("type   ", &Known).is_none());
    }

    #[test]
    fn scrolling_has_a_direction_and_an_optional_amount() {
        assert_eq!(one("scroll down").dy, Some(SCROLL));
        assert_eq!(one("scroll up").dy, Some(-SCROLL));
        assert_eq!(one("scroll down 250").dy, Some(250));
        assert_eq!(one("scroll up 250").dy, Some(-250));
        assert!(command("scroll", &Known).is_none());
        assert!(
            command("scroll down 99999", &Known).is_none(),
            "past the limit of a step"
        );
    }

    #[test]
    fn clicks_go_where_the_pointer_is() {
        assert_eq!(one("click").action, Action::Click);
        assert_eq!(one("double click").action, Action::DoubleClick);
        assert_eq!(one("right click").action, Action::RightClick);
        assert!(one("click").x.is_none());
    }

    #[test]
    fn wait_and_unknown_things() {
        assert_eq!(one("wait").action, Action::Wait);
        assert!(
            command("click the save button", &Known).is_none(),
            "needs to see the screen"
        );
        assert!(command("", &Known).is_none());
        assert!(command("what is the weather", &Known).is_none());
    }

    #[test]
    fn two_commands_joined_by_then_make_two_steps() {
        let steps = command("open chrome then press ctrl+l", &Known).unwrap_or_default();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[1].text.as_deref(), Some("ctrl+l"));
        assert!(
            command("open chrome then do magic", &Known).is_none(),
            "all or nothing"
        );
    }
}
