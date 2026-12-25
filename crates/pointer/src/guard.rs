//! Which steps are put to the person, and how a model is kept from repeating itself.

use crate::step::{Action, Step};

/// Does the person get to see this step before it runs? Clicks, typing, recording and copying always; a key only if
/// it is not plainly safe (tab, escape, arrows, home, end, page keys, or ctrl or primary with one key).
#[must_use]
pub fn needs_review(step: &Step) -> bool {
    match step.action {
        Action::Click
        | Action::DoubleClick
        | Action::RightClick
        | Action::Type
        | Action::Record
        | Action::CopyRegion => true,
        Action::Press => !safe_key(step.text.as_deref().unwrap_or_default()),
        _ => false,
    }
}

fn safe_key(chord: &str) -> bool {
    if [
        "tab",
        "shift+tab",
        "escape",
        "left",
        "right",
        "up",
        "down",
        "home",
        "end",
        "pageup",
        "pagedown",
    ]
    .contains(&chord)
    {
        return true;
    }
    match chord.split_once('+') {
        Some(("primary" | "ctrl", key)) => {
            key.chars().count() == 1
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ",./=[]-".contains(c))
        }
        _ => false,
    }
}

/// The same actions in nearly the same places (within 25 units on the grid): a model asking for what it just asked.
#[must_use]
pub fn repeats_batch(before: &[Step], now: &[Step]) -> bool {
    let near = |a: Option<f64>, b: Option<f64>| (a.unwrap_or(0.0) - b.unwrap_or(0.0)).abs() <= 25.0;
    !now.is_empty()
        && before.len() == now.len()
        && now.iter().zip(before).all(|(n, o)| {
            n.action == o.action
                && n.text == o.text
                && n.dy == o.dy
                && near(n.x, o.x)
                && near(n.y, o.y)
        })
}

/// What a step did, as far as repeating goes. Clicks near each other (within 5 units) are the same click.
#[derive(Debug, Clone, PartialEq)]
enum Signature {
    Point(Action, f64, f64),
    Scroll(i64),
    Text(Action, String),
    Bare(Action),
}

impl Signature {
    fn of(step: &Step) -> Option<Signature> {
        match step.action {
            Action::Click | Action::DoubleClick | Action::RightClick => {
                Some(match (step.x, step.y) {
                    (Some(x), Some(y)) => Signature::Point(step.action, x, y),
                    _ => Signature::Bare(step.action),
                })
            }
            Action::Scroll => Some(Signature::Scroll(step.dy.unwrap_or_default())),
            Action::Press | Action::Type | Action::Open => Some(Signature::Text(
                step.action,
                step.text.clone().unwrap_or_default(),
            )),
            _ => None,
        }
    }

    fn same(&self, other: &Signature) -> bool {
        match (self, other) {
            (Signature::Point(a, ax, ay), Signature::Point(b, bx, by)) => {
                a == b && (ax - bx).abs() < 5.0 && (ay - by).abs() < 5.0
            }
            _ => self == other,
        }
    }
}

/// Refuses a step that repeats one which just changed nothing on screen.
#[derive(Debug, Default)]
pub struct RepeatGuard {
    retry: Option<Signature>,
}

impl RepeatGuard {
    #[must_use]
    pub fn new() -> RepeatGuard {
        RepeatGuard::default()
    }

    /// `Err` with the reason when this step would repeat one that had no visible effect.
    pub fn before(&self, step: &Step) -> Result<(), &'static str> {
        match (Signature::of(step), &self.retry) {
            (Some(now), Some(before)) if now.same(before) => {
                Err("That action had no visible effect.")
            }
            _ => Ok(()),
        }
    }

    /// What happened after the step ran: did the screen change?
    pub fn after(&mut self, step: &Step, changed: bool) {
        if let Some(signature) = Signature::of(step) {
            self.retry = (!changed).then_some(signature);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::step::Effect;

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

    fn click(x: f64, y: f64) -> Step {
        Step {
            x: Some(x),
            y: Some(y),
            ..step(Action::Click)
        }
    }

    fn press(chord: &str) -> Step {
        Step {
            text: Some(chord.to_owned()),
            ..step(Action::Press)
        }
    }

    #[test]
    fn clicks_typing_recording_and_copying_are_put_to_the_person() {
        for action in [
            Action::Click,
            Action::DoubleClick,
            Action::RightClick,
            Action::Type,
            Action::Record,
            Action::CopyRegion,
        ] {
            assert!(needs_review(&step(action)), "{action:?}");
        }
    }

    #[test]
    fn looking_around_is_not() {
        for action in [
            Action::Scroll,
            Action::Wait,
            Action::Move,
            Action::Open,
            Action::Label,
            Action::Boxed,
            Action::Line,
        ] {
            assert!(!needs_review(&step(action)), "{action:?}");
        }
    }

    #[test]
    fn plainly_safe_keys_are_not_but_enter_is() {
        for chord in [
            "tab",
            "shift+tab",
            "escape",
            "left",
            "pagedown",
            "home",
            "ctrl+c",
            "primary+z",
            "ctrl+=",
        ] {
            assert!(!needs_review(&press(chord)), "{chord}");
        }
        for chord in ["enter", "space", "ctrl+enter", "alt+f4", "delete", "meta+r"] {
            assert!(needs_review(&press(chord)), "{chord}");
        }
    }

    #[test]
    fn a_batch_that_asks_for_nearly_the_same_again_is_a_repeat() {
        let before = [click(500.0, 500.0)];
        assert!(repeats_batch(&before, &[click(520.0, 480.0)]));
        assert!(!repeats_batch(&before, &[click(530.0, 500.0)]));
        assert!(!repeats_batch(
            &before,
            &[click(500.0, 500.0), click(1.0, 1.0)]
        ));
        assert!(!repeats_batch(
            &before,
            &[Step {
                action: Action::DoubleClick,
                ..click(500.0, 500.0)
            }]
        ));
        let typed = |t: &str| Step {
            text: Some(t.to_owned()),
            ..step(Action::Type)
        };
        assert!(repeats_batch(&[typed("a")], &[typed("a")]));
        assert!(!repeats_batch(&[typed("a")], &[typed("b")]));
        assert!(
            !repeats_batch(&[], &[]),
            "nothing was asked, so nothing repeats"
        );
    }

    #[test]
    fn a_click_that_changed_nothing_is_not_sent_again_in_nearly_the_same_place() {
        let mut guard = RepeatGuard::new();
        assert_eq!(guard.before(&click(500.0, 500.0)), Ok(()));
        guard.after(&click(500.0, 500.0), false);
        assert!(guard.before(&click(502.0, 501.0)).is_err());
        assert_eq!(
            guard.before(&click(520.0, 500.0)),
            Ok(()),
            "somewhere else is a new try"
        );
    }

    #[test]
    fn once_the_screen_changes_the_slate_is_clean() {
        let mut guard = RepeatGuard::new();
        guard.after(&click(500.0, 500.0), false);
        guard.after(&click(100.0, 100.0), true);
        assert_eq!(guard.before(&click(500.0, 500.0)), Ok(()));
    }

    #[test]
    fn scrolling_and_typing_repeats_are_caught_by_their_own_signature() {
        let mut guard = RepeatGuard::new();
        let scroll = Step {
            dy: Some(300),
            ..step(Action::Scroll)
        };
        guard.after(&scroll, false);
        assert!(guard.before(&scroll).is_err());
        assert_eq!(
            guard.before(&Step {
                dy: Some(-300),
                ..step(Action::Scroll)
            }),
            Ok(())
        );
    }

    #[test]
    fn steps_that_do_not_act_never_set_or_trip_the_guard() {
        let mut guard = RepeatGuard::new();
        guard.after(&step(Action::Wait), false);
        assert_eq!(guard.before(&step(Action::Wait)), Ok(()));
    }
}
