//! Running a checked batch: one step at a time, each put to the person when it should be, the pointer watched, and the
//! screen looked at afterwards. The screen and the input devices are behind [`Driver`], so this is all testable.

use crate::cost::{self, Context, Cost, Platform};
use crate::guard::{self, RepeatGuard};
use crate::screen::{self, Bounds};
use crate::step::{Action, Step};
use crate::watch::{self, Mode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
}

/// The computer, as far as acting on it goes.
pub trait Driver {
    fn bounds(&self) -> Bounds;
    fn cursor(&self) -> (f64, f64);
    /// The name of the control under a pixel, if the accessibility tree can say.
    fn item_at(&self, point: (i32, i32)) -> Option<String>;
    /// The program in front.
    fn app(&self) -> Option<String>;
    fn move_to(&mut self, point: (i32, i32));
    fn click(&mut self, point: (i32, i32), button: Button, count: u8);
    fn scroll(&mut self, dy: i64);
    fn press(&mut self, chord: &str);
    fn type_text(&mut self, text: &str);
    /// Starts the app and waits for it to be the one in front. False if it never came to the front, so nothing is
    /// typed into whatever was there before.
    fn open(&mut self, app: &str) -> bool;
    fn pause(&mut self, ms: u64);
    /// The screen as a small picture for a model to read, if this driver can take one.
    fn screenshot(&mut self) -> Option<crate::vision::Shot> {
        None
    }
    /// Take note of the screen before a step acts, for `changed` to compare with.
    fn look(&mut self);
    /// Did the screen change since the last `look`? It may wait a moment and look again if the app is slow to draw.
    fn changed(&mut self) -> bool;
}

/// The person's say on a step. `hand` means a model's say-so is not enough: money, deletion, commands, unnamed clicks.
pub trait Approver {
    fn approve(&mut self, step: &Step, cost: Option<Cost>, hand: bool) -> bool;
}

/// Which steps are put to the person.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Review {
    Never,
    /// Only steps that could cost something.
    Matters,
    Clicks,
    /// Every step that needs review at all.
    All,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub review: Review,
    pub mode: Mode,
    pub platform: Platform,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Steps that ran.
    pub done: usize,
    /// Why the batch stopped early, in words for the person.
    pub stopped: Option<String>,
}

fn is_click(step: &Step) -> bool {
    matches!(
        step.action,
        Action::Click | Action::DoubleClick | Action::RightClick
    )
}

fn asks(review: Review, step: &Step, cost: Option<Cost>) -> bool {
    match review {
        Review::Never => false,
        Review::Matters => cost.is_some(),
        Review::Clicks => is_click(step),
        Review::All => true,
    }
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Run the steps in order. Stops at the first one the person refuses, the first time they take the pointer, and the
/// first step that changed nothing. The driver's own settling delays (after opening an app, after typing) are its job.
pub fn run(
    steps: &[Step],
    driver: &mut dyn Driver,
    approver: &mut dyn Approver,
    guard: &mut RepeatGuard,
    options: &Options,
) -> Report {
    let mut report = Report::default();
    let mut last: Option<(f64, f64)> = None;
    for step in steps {
        if last.is_some_and(|put| distance(driver.cursor(), put) > watch::limit(options.mode)) {
            report.stopped = Some("You took control".into());
            return report;
        }
        if let Err(why) = guard.before(step) {
            report.stopped = Some(why.into());
            return report;
        }
        let bounds = driver.bounds();
        let target = match (step.x, step.y) {
            (Some(x), Some(y)) => Some(screen::to_pixel(bounds, x, y)),
            _ if is_click(step) => {
                let (x, y) = driver.cursor();
                #[allow(clippy::cast_possible_truncation)]
                Some((x.round() as i32, y.round() as i32))
            }
            _ => None,
        };
        let item = target
            .filter(|_| is_click(step))
            .and_then(|point| driver.item_at(point));
        let app = driver.app();
        let cost = cost::cost(
            step,
            Context {
                item: item.as_deref(),
                app: app.as_deref(),
            },
            options.platform,
        );
        let hand = cost::needs_hand(step, cost, item.as_deref());
        let wanted = hand || (guard::needs_review(step) && asks(options.review, step, cost));
        if wanted && !approver.approve(step, cost, hand) {
            report.stopped = Some("Action cancelled".into());
            return report;
        }
        let text = step.text.as_deref().unwrap_or_default();
        if !matches!(step.action, Action::Move | Action::Wait) {
            driver.look();
        }
        match step.action {
            Action::Click | Action::DoubleClick | Action::RightClick => {
                let point = target.unwrap_or_default();
                if step.x.is_some() {
                    driver.move_to(point);
                    last = Some((f64::from(point.0), f64::from(point.1)));
                }
                let (button, count) = match step.action {
                    Action::DoubleClick => (Button::Left, 2),
                    Action::RightClick => (Button::Right, 1),
                    _ => (Button::Left, 1),
                };
                driver.click(point, button, count);
            }
            Action::Move => {
                let point = target.unwrap_or_default();
                driver.move_to(point);
                last = Some((f64::from(point.0), f64::from(point.1)));
            }
            Action::Scroll => driver.scroll(step.dy.unwrap_or_default()),
            Action::Press => driver.press(text),
            Action::Type => driver.type_text(text),
            Action::Open => {
                if !driver.open(text) {
                    report.stopped = Some(format!("{text} did not come to the front"));
                    return report;
                }
            }
            Action::Wait => driver.pause(400),
            Action::Label | Action::Boxed | Action::Line | Action::CopyRegion | Action::Record => {
                report.stopped =
                    Some(format!("{:?} is not available yet", step.action).to_lowercase());
                return report;
            }
        }
        report.done += 1;
        if !matches!(step.action, Action::Move | Action::Wait) {
            let changed = driver.changed();
            guard.after(step, changed);
            if !changed {
                report.stopped = Some(
                    format!(
                        "The screen showed no visible change after {:?}",
                        step.action
                    )
                    .to_lowercase(),
                );
                return report;
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::step::{Action, Effect};
    use crate::watch::Mode;

    #[derive(Default)]
    struct Fake {
        calls: Vec<String>,
        cursor: (f64, f64),
        item: Option<String>,
        app: Option<String>,
        /// What `changed` answers, in turn; true once they run out.
        changes: Vec<bool>,
        /// Where the person drags the pointer after the first `move_to`.
        hijack: Option<(f64, f64)>,
        looks: usize,
        /// An app that never comes to the front.
        stuck: bool,
    }

    impl Driver for Fake {
        fn bounds(&self) -> Bounds {
            Bounds {
                x: 0,
                y: 0,
                width: 1000,
                height: 500,
            }
        }
        fn cursor(&self) -> (f64, f64) {
            self.cursor
        }
        fn item_at(&self, _: (i32, i32)) -> Option<String> {
            self.item.clone()
        }
        fn app(&self) -> Option<String> {
            self.app.clone()
        }
        fn move_to(&mut self, p: (i32, i32)) {
            self.calls.push(format!("move {},{}", p.0, p.1));
            self.cursor = self
                .hijack
                .take()
                .unwrap_or((f64::from(p.0), f64::from(p.1)));
        }
        fn click(&mut self, p: (i32, i32), b: Button, n: u8) {
            self.calls.push(format!("click {},{} {b:?} x{n}", p.0, p.1));
        }
        fn scroll(&mut self, dy: i64) {
            self.calls.push(format!("scroll {dy}"));
        }
        fn press(&mut self, c: &str) {
            self.calls.push(format!("press {c}"));
        }
        fn type_text(&mut self, t: &str) {
            self.calls.push(format!("type {t}"));
        }
        fn open(&mut self, a: &str) -> bool {
            self.calls.push(format!("open {a}"));
            !self.stuck
        }
        fn pause(&mut self, ms: u64) {
            self.calls.push(format!("pause {ms}"));
        }
        fn look(&mut self) {
            self.looks += 1;
        }
        fn changed(&mut self) -> bool {
            if self.changes.is_empty() {
                true
            } else {
                self.changes.remove(0)
            }
        }
    }

    struct Says {
        yes: bool,
        asked: Vec<(Action, Option<Cost>, bool)>,
    }

    impl Approver for Says {
        fn approve(&mut self, step: &Step, cost: Option<Cost>, hand: bool) -> bool {
            self.asked.push((step.action, cost, hand));
            self.yes
        }
    }

    fn yes() -> Says {
        Says {
            yes: true,
            asked: Vec::new(),
        }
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

    fn click_at(x: f64, y: f64) -> Step {
        Step {
            x: Some(x),
            y: Some(y),
            ..step(Action::Click)
        }
    }

    const OPTIONS: Options = Options {
        review: Review::All,
        mode: Mode::Standard,
        platform: Platform::Windows,
    };

    fn go(steps: &[Step], driver: &mut Fake, approver: &mut Says) -> Report {
        run(steps, driver, approver, &mut RepeatGuard::new(), &OPTIONS)
    }

    #[test]
    fn a_click_lands_on_the_pixel_the_grid_point_means() {
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let report = go(&[click_at(500.0, 500.0)], &mut fake, &mut yes());
        assert_eq!(
            report,
            Report {
                done: 1,
                stopped: None
            }
        );
        assert_eq!(fake.calls, ["move 500,250", "click 500,250 Left x1"]);
    }

    #[test]
    fn double_and_right_clicks_say_which() {
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let double = Step {
            action: Action::DoubleClick,
            ..click_at(0.0, 0.0)
        };
        let right = Step {
            action: Action::RightClick,
            ..click_at(1000.0, 1000.0)
        };
        go(&[double, right], &mut fake, &mut yes());
        assert!(
            fake.calls.contains(&"click 0,0 Left x2".to_owned()),
            "{:?}",
            fake.calls
        );
        assert!(
            fake.calls.contains(&"click 999,499 Right x1".to_owned()),
            "{:?}",
            fake.calls
        );
    }

    #[test]
    fn a_click_without_a_position_goes_where_the_pointer_is() {
        let mut fake = Fake {
            cursor: (300.0, 200.0),
            item: Some("OK".into()),
            ..Fake::default()
        };
        go(&[step(Action::Click)], &mut fake, &mut yes());
        assert_eq!(fake.calls, ["click 300,200 Left x1"]);
    }

    #[test]
    fn a_refused_step_does_not_run_and_stops_the_batch() {
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let mut no = Says {
            yes: false,
            asked: Vec::new(),
        };
        let report = go(
            &[click_at(1.0, 1.0), click_at(2.0, 2.0)],
            &mut fake,
            &mut no,
        );
        assert_eq!(
            report,
            Report {
                done: 0,
                stopped: Some("Action cancelled".into())
            }
        );
        assert!(fake.calls.is_empty(), "{:?}", fake.calls);
    }

    #[test]
    fn the_person_is_told_what_it_could_cost_and_whether_it_needs_their_hand() {
        let mut fake = Fake {
            item: Some("Delete account".into()),
            ..Fake::default()
        };
        let mut says = yes();
        go(&[click_at(5.0, 5.0)], &mut fake, &mut says);
        assert_eq!(says.asked, [(Action::Click, Some(Cost::Delete), true)]);
    }

    #[test]
    fn a_click_on_something_nameless_needs_a_hand() {
        let mut fake = Fake::default();
        let mut says = yes();
        go(&[click_at(5.0, 5.0)], &mut fake, &mut says);
        assert_eq!(says.asked, [(Action::Click, None, true)]);
    }

    #[test]
    fn review_never_asks_but_the_hand_rule_still_does() {
        let options = Options {
            review: Review::Never,
            ..OPTIONS
        };
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let mut says = yes();
        run(
            &[click_at(5.0, 5.0)],
            &mut fake,
            &mut says,
            &mut RepeatGuard::new(),
            &options,
        );
        assert!(says.asked.is_empty());
        let mut risky = Fake {
            item: Some("Pay now".into()),
            ..Fake::default()
        };
        run(
            &[click_at(5.0, 5.0)],
            &mut risky,
            &mut says,
            &mut RepeatGuard::new(),
            &options,
        );
        assert_eq!(says.asked, [(Action::Click, Some(Cost::Pay), true)]);
    }

    #[test]
    fn matters_asks_only_when_something_could_cost() {
        let options = Options {
            review: Review::Matters,
            ..OPTIONS
        };
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let mut says = yes();
        run(
            &[click_at(5.0, 5.0)],
            &mut fake,
            &mut says,
            &mut RepeatGuard::new(),
            &options,
        );
        assert!(says.asked.is_empty());
    }

    #[test]
    fn scrolling_pressing_typing_opening_and_waiting_reach_the_driver() {
        let mut fake = Fake {
            app: Some("notepad.exe".into()),
            ..Fake::default()
        };
        let steps = [
            Step {
                dy: Some(-300),
                ..step(Action::Scroll)
            },
            Step {
                text: Some("ctrl+c".into()),
                ..step(Action::Press)
            },
            Step {
                text: Some("hello".into()),
                ..step(Action::Type)
            },
            Step {
                text: Some("chrome".into()),
                ..step(Action::Open)
            },
            step(Action::Wait),
        ];
        let report = go(&steps, &mut fake, &mut yes());
        assert_eq!(
            report,
            Report {
                done: 5,
                stopped: None
            }
        );
        assert_eq!(
            fake.calls,
            [
                "scroll -300",
                "press ctrl+c",
                "type hello",
                "open chrome",
                "pause 400"
            ]
        );
    }

    #[test]
    fn the_person_moving_the_pointer_between_steps_ends_the_run() {
        let mut fake = Fake {
            item: Some("OK".into()),
            hijack: Some((900.0, 450.0)),
            ..Fake::default()
        };
        let report = go(
            &[click_at(500.0, 500.0), click_at(100.0, 100.0)],
            &mut fake,
            &mut yes(),
        );
        assert_eq!(report.stopped.as_deref(), Some("You took control"));
        assert_eq!(report.done, 1);
        assert_eq!(
            fake.calls.iter().filter(|c| c.starts_with("click")).count(),
            1
        );
    }

    #[test]
    fn a_step_that_changed_nothing_ends_the_batch_and_is_not_repeated() {
        let mut fake = Fake {
            item: Some("OK".into()),
            changes: vec![false],
            ..Fake::default()
        };
        let mut guard = RepeatGuard::new();
        let steps = [click_at(500.0, 500.0), click_at(10.0, 10.0)];
        let first = run(&steps, &mut fake, &mut yes(), &mut guard, &OPTIONS);
        assert_eq!(first.done, 1);
        assert!(
            first
                .stopped
                .as_deref()
                .is_some_and(|s| s.contains("no visible")),
            "{first:?}"
        );
        let again = run(
            &[click_at(502.0, 501.0)],
            &mut fake,
            &mut yes(),
            &mut guard,
            &OPTIONS,
        );
        assert_eq!(
            again,
            Report {
                done: 0,
                stopped: Some("That action had no visible effect.".into())
            }
        );
    }

    #[test]
    fn looking_steps_are_not_checked_for_a_change() {
        let mut fake = Fake {
            changes: vec![false, false],
            ..Fake::default()
        };
        let steps = [
            step(Action::Wait),
            Step {
                x: Some(1.0),
                y: Some(1.0),
                ..step(Action::Move)
            },
        ];
        assert_eq!(
            go(&steps, &mut fake, &mut yes()),
            Report {
                done: 2,
                stopped: None
            }
        );
    }

    #[test]
    fn the_screen_is_looked_at_before_each_acting_step_and_not_for_waiting_or_moving() {
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let steps = [
            step(Action::Wait),
            click_at(1.0, 1.0),
            Step {
                dy: Some(10),
                ..step(Action::Scroll)
            },
            Step {
                x: Some(2.0),
                y: Some(2.0),
                ..step(Action::Move)
            },
        ];
        go(&steps, &mut fake, &mut yes());
        assert_eq!(fake.looks, 2);
    }

    #[test]
    fn nothing_is_typed_if_the_opened_app_never_came_to_the_front() {
        let mut fake = Fake {
            stuck: true,
            ..Fake::default()
        };
        let steps = [
            Step {
                text: Some("notepad".into()),
                ..step(Action::Open)
            },
            Step {
                text: Some("secret".into()),
                ..step(Action::Type)
            },
        ];
        let report = go(&steps, &mut fake, &mut yes());
        assert_eq!(
            report.stopped.as_deref(),
            Some("notepad did not come to the front")
        );
        assert_eq!(fake.calls, ["open notepad"]);
    }
}
