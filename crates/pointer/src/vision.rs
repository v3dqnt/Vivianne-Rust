//! The loop for a request that needs eyes ("click the save button", "search for cats"): look at the screen, ask a model
//! for up to four steps or an answer, run them, look again. The model sits behind [`Eyes`], so any vision model can be
//! plugged in (a local fine-tune, or a provider's), and all of this is tested with a fake.

use crate::cost::Platform;
use crate::exec::{Approver, Driver, Options, Review};
use crate::guard::{self, RepeatGuard};
use crate::step::{Apps, Step};
use crate::watch::Mode;

/// The most steps a model may ask for at once.
pub const MAX_STEPS_PER_ROUND: usize = 4;
/// The most times the screen is looked at for one request.
pub const MAX_ROUNDS: usize = 12;

/// A small picture of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shot {
    pub width: u32,
    pub height: u32,
    /// `image/jpeg` or `image/png`.
    pub media_type: String,
    pub bytes: Vec<u8>,
}

/// The model that reads the screen. It answers with JSON text as [`prompt`] describes.
pub trait Eyes {
    /// # Errors
    /// Why the model could not answer, in words for the person.
    fn look(&mut self, prompt: &str, shot: &Shot) -> Result<String, String>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Decision {
    Steps(Vec<Step>),
    Answer(String),
}

/// What to tell the model: the task, how the grid works, the shape of the reply, and what has happened so far.
#[must_use]
pub fn prompt(task: &str, notes: &[String]) -> String {
    let mut text = format!(
        "You control the person's computer by looking at a picture of the screen. Task: {task}\n\
         Positions are x and y from 0 to 1000 across the picture, (0,0) at the top left.\n\
         Reply with JSON only. Either up to {MAX_STEPS_PER_ROUND} steps: \
         {{\"steps\":[{{\"action\":\"click\",\"effect\":\"none\",\"x\":500,\"y\":500}}]}}\n\
         or, when the task is done or only needed an answer: {{\"answer\":\"what you found or did\"}}\n\
         Actions: click, double_click, right_click (x, y), scroll (dy, positive is down), press (text: a key or chord such as ctrl+l or enter), \
         type (text), open (text: an app name), wait. Every step has an effect: none, pay, delete, run, send, move or agree. \
         Say pay, delete, run or send honestly; those are handed to the person. Act on one thing at a time and look again."
    );
    if !notes.is_empty() {
        text.push_str("\nSo far:\n");
        for note in notes {
            text.push_str("- ");
            text.push_str(note);
            text.push('\n');
        }
    }
    text
}

/// The first JSON value in a reply: the span from the first `{` or `[` to the last matching closer.
fn json_in(reply: &str) -> Option<&str> {
    let open = reply.find(['{', '['])?;
    let close = if reply.as_bytes()[open] == b'{' {
        reply.rfind('}')?
    } else {
        reply.rfind(']')?
    };
    reply.get(open..=close)
}

/// Reads a model's reply: JSON steps (an object with `steps`, or a bare list) or `{"answer": "..."}`, with or without
/// a code fence or a sentence around it.
///
/// # Errors
/// The reply had no JSON, or the steps were not allowed.
pub fn decide(reply: &str, apps: &dyn Apps) -> Result<Decision, String> {
    let json = json_in(reply).ok_or("there was no JSON in the reply")?;
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(json)
        && let Some(answer) = value.get("answer").and_then(serde_json::Value::as_str)
    {
        return Ok(Decision::Answer(answer.to_owned()));
    }
    let steps = crate::step::parse(json, apps).map_err(|e| e.to_string())?;
    if steps.len() > MAX_STEPS_PER_ROUND {
        return Err(format!(
            "{} steps at once; at most {MAX_STEPS_PER_ROUND}",
            steps.len()
        ));
    }
    Ok(Decision::Steps(steps))
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// What the model said when it finished, if it did.
    pub answer: Option<String>,
    pub steps_run: usize,
    pub rounds: usize,
    /// Why it stopped without an answer.
    pub stopped: Option<String>,
}

fn said(step: &Step) -> String {
    let at = step
        .x
        .zip(step.y)
        .map(|(x, y)| format!(" at {x:.0},{y:.0}"))
        .unwrap_or_default();
    let with = step
        .text
        .as_ref()
        .map(|t| format!(" {t:?}"))
        .unwrap_or_default();
    let by = step.dy.map(|d| format!(" by {d}")).unwrap_or_default();
    format!("{:?}{with}{at}{by}", step.action).to_lowercase()
}

/// Does what the person asked, looking at the screen between steps. Stops with an answer, when the model repeats itself,
/// when the person refuses a step or takes the mouse, and after [`MAX_ROUNDS`].
pub fn task(
    request: &str,
    driver: &mut dyn Driver,
    eyes: &mut dyn Eyes,
    approver: &mut dyn Approver,
    apps: &dyn Apps,
    platform: Platform,
) -> Outcome {
    let options = Options {
        review: Review::All,
        mode: Mode::Standard,
        platform,
    };
    let mut guard = RepeatGuard::new();
    let mut out = Outcome::default();
    let mut notes: Vec<String> = Vec::new();
    let mut previous: Vec<Step> = Vec::new();
    let mut unreadable = 0;
    while out.rounds < MAX_ROUNDS {
        let Some(shot) = driver.screenshot() else {
            out.stopped = Some("the screen could not be captured".into());
            return out;
        };
        out.rounds += 1;
        let reply = match eyes.look(&prompt(request, &notes), &shot) {
            Ok(reply) => reply,
            Err(why) => {
                out.stopped = Some(why);
                return out;
            }
        };
        let steps = match decide(&reply, apps) {
            Ok(Decision::Answer(answer)) => {
                out.answer = Some(answer);
                return out;
            }
            Ok(Decision::Steps(steps)) => steps,
            Err(why) => {
                unreadable += 1;
                if unreadable > 1 {
                    out.stopped = Some(format!("the model did not understand the format ({why})"));
                    return out;
                }
                notes.push(format!(
                    "your last reply could not be read: {why}. Reply with JSON only."
                ));
                continue;
            }
        };
        unreadable = 0;
        if guard::repeats_batch(&previous, &steps) {
            out.stopped = Some("the model repeated itself".into());
            return out;
        }
        let report = crate::exec::run(&steps, driver, approver, &mut guard, &options);
        out.steps_run += report.done;
        for step in steps.iter().take(report.done) {
            notes.push(format!("did {}", said(step)));
        }
        if let Some(why) = report.stopped {
            // The person refusing or taking over ends it; a step that did nothing is told to the model.
            if why == "Action cancelled" || why == "You took control" {
                out.stopped = Some(why);
                return out;
            }
            notes.push(format!("stopped: {why}"));
        }
        previous = steps;
    }
    out.stopped = Some("ran out of rounds".into());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::exec::Button;
    use crate::screen::Bounds;
    use crate::step::Action;

    struct Apps0;
    impl Apps for Apps0 {
        fn resolve(&self, name: &str) -> Option<String> {
            (name == "chrome").then(|| name.to_owned())
        }
    }

    struct Yes;
    impl Approver for Yes {
        fn approve(&mut self, _: &Step, _: Option<crate::cost::Cost>, _: bool) -> bool {
            true
        }
    }

    #[derive(Default)]
    struct Fake {
        calls: Vec<String>,
        shots: usize,
        blind: bool,
    }

    impl Driver for Fake {
        fn bounds(&self) -> Bounds {
            Bounds {
                x: 0,
                y: 0,
                width: 1000,
                height: 1000,
            }
        }
        fn cursor(&self) -> (f64, f64) {
            (0.0, 0.0)
        }
        fn item_at(&self, _: (i32, i32)) -> Option<String> {
            Some("OK".into())
        }
        fn app(&self) -> Option<String> {
            None
        }
        fn move_to(&mut self, _: (i32, i32)) {}
        fn click(&mut self, p: (i32, i32), _: Button, _: u8) {
            self.calls.push(format!("click {},{}", p.0, p.1));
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
            true
        }
        fn pause(&mut self, _: u64) {}
        fn screenshot(&mut self) -> Option<Shot> {
            self.shots += 1;
            (!self.blind).then(|| Shot {
                width: 640,
                height: 360,
                media_type: "image/jpeg".into(),
                bytes: vec![1, 2, 3],
            })
        }
        fn look(&mut self) {}
        fn changed(&mut self) -> bool {
            true
        }
    }

    /// Answers from a script, and keeps what it was asked.
    struct Script {
        replies: Vec<String>,
        asked: Vec<String>,
    }

    impl Script {
        fn new(replies: &[&str]) -> Script {
            Script {
                replies: replies.iter().map(|r| (*r).to_owned()).collect(),
                asked: Vec::new(),
            }
        }
    }

    impl Eyes for Script {
        fn look(&mut self, prompt: &str, _: &Shot) -> Result<String, String> {
            self.asked.push(prompt.to_owned());
            if self.replies.is_empty() {
                Err("the model is gone".into())
            } else {
                Ok(self.replies.remove(0))
            }
        }
    }

    fn go(task_text: &str, fake: &mut Fake, eyes: &mut Script) -> Outcome {
        task(task_text, fake, eyes, &mut Yes, &Apps0, Platform::Windows)
    }

    const CLICK: &str = r#"{"steps":[{"action":"click","effect":"none","x":300,"y":400}]}"#;

    #[test]
    fn the_prompt_carries_the_task_the_grid_and_what_happened() {
        let text = prompt(
            "click save",
            &["clicked at 10,10: nothing changed".to_owned()],
        );
        assert!(text.contains("click save"));
        assert!(text.contains("0 to 1000"));
        assert!(text.contains("answer"));
        assert!(text.contains("nothing changed"));
        for action in [
            "click",
            "double_click",
            "right_click",
            "scroll",
            "press",
            "type",
            "open",
            "wait",
        ] {
            assert!(text.contains(action), "{action}");
        }
    }

    #[test]
    fn replies_are_read_with_or_without_a_fence_or_chatter() {
        let steps = decide(CLICK, &Apps0).unwrap_or(Decision::Answer(String::new()));
        assert!(
            matches!(&steps, Decision::Steps(s) if s.len() == 1 && s[0].action == Action::Click)
        );
        let fenced = format!("Sure!\n```json\n{CLICK}\n```\nDone.");
        assert_eq!(decide(&fenced, &Apps0), decide(CLICK, &Apps0));
        let bare = r#"[{"action":"wait","effect":"none"}]"#;
        assert!(matches!(decide(bare, &Apps0), Ok(Decision::Steps(s)) if s.len() == 1));
        assert_eq!(
            decide(r#"{"answer":"It is 5 pm"}"#, &Apps0),
            Ok(Decision::Answer("It is 5 pm".into()))
        );
    }

    #[test]
    fn unreadable_replies_and_too_many_steps_are_refused() {
        assert!(decide("I cannot see", &Apps0).is_err());
        assert!(
            decide(
                r#"{"steps":[{"action":"open","effect":"none","text":"regedit"}]}"#,
                &Apps0
            )
            .is_err()
        );
        let five = [r#"{"action":"wait","effect":"none"}"#; 5].join(",");
        assert!(
            decide(&format!(r#"{{"steps":[{five}]}}"#), &Apps0).is_err(),
            "more than four at once"
        );
    }

    #[test]
    fn it_looks_acts_looks_again_and_stops_on_an_answer() {
        let mut fake = Fake::default();
        let mut eyes = Script::new(&[CLICK, r#"{"answer":"Saved."}"#]);
        let out = go("save the file", &mut fake, &mut eyes);
        assert_eq!(
            out,
            Outcome {
                answer: Some("Saved.".into()),
                steps_run: 1,
                rounds: 2,
                stopped: None
            }
        );
        assert_eq!(fake.calls, ["click 300,400"]);
        assert_eq!(fake.shots, 2);
        assert!(
            eyes.asked[1].contains("click"),
            "the second look is told what was done"
        );
    }

    #[test]
    fn a_model_that_asks_for_the_same_again_is_stopped() {
        let mut fake = Fake::default();
        let mut eyes = Script::new(&[CLICK, CLICK, CLICK]);
        let out = go("do it", &mut fake, &mut eyes);
        assert_eq!(out.stopped.as_deref(), Some("the model repeated itself"));
        assert_eq!(fake.calls.len(), 1, "the repeat never ran");
    }

    #[test]
    fn it_gives_up_after_the_most_rounds() {
        let mut fake = Fake::default();
        let steps: Vec<String> = (0..20)
            .map(|i| {
                format!(
                    r#"{{"steps":[{{"action":"click","effect":"none","x":{},"y":{}}}]}}"#,
                    100 + i * 40,
                    100 + i * 40
                )
            })
            .collect();
        let refs: Vec<&str> = steps.iter().map(String::as_str).collect();
        let out = go("never done", &mut fake, &mut Script::new(&refs));
        assert_eq!(out.rounds, MAX_ROUNDS);
        assert_eq!(out.stopped.as_deref(), Some("ran out of rounds"));
    }

    #[test]
    fn a_screen_that_cannot_be_seen_or_a_gone_model_stops_it_plainly() {
        let mut blind = Fake {
            blind: true,
            ..Fake::default()
        };
        let out = go("x", &mut blind, &mut Script::new(&[CLICK]));
        assert_eq!(
            out.stopped.as_deref(),
            Some("the screen could not be captured")
        );
        let mut fake = Fake::default();
        let out = go("x", &mut fake, &mut Script::new(&[]));
        assert_eq!(out.stopped.as_deref(), Some("the model is gone"));
    }

    #[test]
    fn a_bad_reply_is_told_to_the_model_once_and_then_it_stops() {
        let mut fake = Fake::default();
        let mut eyes = Script::new(&["no idea", r#"{"answer":"ok"}"#]);
        let out = go("x", &mut fake, &mut eyes);
        assert_eq!(out.answer.as_deref(), Some("ok"));
        assert!(
            eyes.asked[1].contains("could not be read"),
            "{}",
            eyes.asked[1]
        );
        let out = go(
            "x",
            &mut Fake::default(),
            &mut Script::new(&["no", "still no"]),
        );
        assert!(out.stopped.is_some_and(|s| s.contains("not understand")));
    }

    #[test]
    fn a_step_the_person_refuses_ends_the_task() {
        struct No;
        impl Approver for No {
            fn approve(&mut self, _: &Step, _: Option<crate::cost::Cost>, _: bool) -> bool {
                false
            }
        }
        let mut fake = Fake::default();
        let out = task(
            "x",
            &mut fake,
            &mut Script::new(&[CLICK]),
            &mut No,
            &Apps0,
            Platform::Windows,
        );
        assert_eq!(out.stopped.as_deref(), Some("Action cancelled"));
        assert!(fake.calls.is_empty());
    }
}
