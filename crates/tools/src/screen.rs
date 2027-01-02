//! `desktop_steps`: the model acts on the screen by position, a few steps at a time (a port of the design of Opensky).
//! The steps are checked, run and watched by `vivianne_pointer`; this file is only the tool around it. It is off until
//! the person turns computer use on, and every call asks like any tool that changes things.

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_pointer::cost::Platform;
use vivianne_pointer::exec::{self, Approver, Driver, Options, Review};
use vivianne_pointer::guard::RepeatGuard;
use vivianne_pointer::step::{self, Apps, Step};
use vivianne_pointer::watch::Mode;

pub use vivianne_pointer::bar::{Event, Surface};
pub use vivianne_pointer::vision::{Eyes, Shot};

use crate::{Tool, ToolResult};

/// The tool's name.
pub const NAME: &str = "desktop_steps";

/// Acts on the screen.
#[derive(Debug, Default)]
pub struct DesktopSteps;

const DESCRIPTION: &str = "Act on the screen by position, one to eight steps per call. Positions are x and y from 0 to 1000 across the screen. Each step has an action (from the list in its schema) and an effect: what it could cost (none, pay, delete, run, send, move, agree). Say pay, delete, run or send honestly: those steps are handed to the person. Click a control by position, then look at the result before the next call. Returns what ran and why it stopped, if it did.";

/// What the model can ask for.
fn parameters() -> Value {
    json!({
        "type": "object",
        "properties": {
            "steps": {
                "type": "array",
                "minItems": 1,
                "maxItems": step::MAX_STEPS,
                "items": {
                    "type": "object",
                    "properties": {
                        "action": {"type": "string", "enum": ["open", "move", "click", "double_click", "right_click", "scroll", "press", "type", "wait"]},
                        "effect": {"type": "string", "enum": ["none", "pay", "delete", "run", "send", "move", "agree"]},
                        "x": {"type": "number", "description": "0 to 1000 across the screen"},
                        "y": {"type": "number", "description": "0 to 1000 down the screen"},
                        "text": {"type": "string", "description": "the app to open, the keys to press (ctrl+c, enter), or the text to type"},
                        "dy": {"type": "integer", "description": "scroll amount, positive is down"}
                    },
                    "required": ["action", "effect"]
                }
            }
        },
        "required": ["steps"]
    })
}

/// No app may be opened (a system without a driver yet).
#[cfg(any(test, not(windows)))]
struct NoApps;

#[cfg(any(test, not(windows)))]
impl Apps for NoApps {
    fn resolve(&self, _name: &str) -> Option<String> {
        None
    }
}

/// Steps that need the person's own hand are refused here: the call itself was already put to them as a whole, and a
/// model's say-so is not enough for money, deletion, commands or a click on something unnamed.
struct RefuseHand {
    refused: Vec<String>,
}

impl Approver for RefuseHand {
    fn approve(
        &mut self,
        step: &Step,
        _cost: Option<vivianne_pointer::cost::Cost>,
        hand: bool,
    ) -> bool {
        if hand {
            self.refused
                .push(format!("{:?}", step.action).to_lowercase());
        }
        !hand
    }
}

/// Parses and runs a batch against any driver, for a model: nothing that needs the person's hand runs.
fn batch(args: &Value, driver: &mut dyn Driver, apps: &dyn Apps, platform: Platform) -> ToolResult {
    let steps = match step::parse(&args.to_string(), apps) {
        Ok(steps) => steps,
        Err(error) => return ToolResult::error(format!("desktop_steps: {error}")),
    };
    let mut approver = RefuseHand {
        refused: Vec::new(),
    };
    let report = run_steps(&steps, driver, &mut approver, platform);
    let mut text = format!("{} of {} steps ran.", report.done, steps.len());
    if !approver.refused.is_empty() {
        text.push_str(" A step needs the person's own hand (money, deletion, a command, or an unnamed control), so it did not run. Ask them to do it.");
    } else if let Some(why) = &report.stopped {
        text.push(' ');
        text.push_str(why);
        text.push('.');
    }
    ToolResult::ok(text)
}

fn run_steps(
    steps: &[Step],
    driver: &mut dyn Driver,
    approver: &mut dyn Approver,
    platform: Platform,
) -> exec::Report {
    let options = Options {
        review: Review::All,
        mode: Mode::Standard,
        platform,
    };
    exec::run(steps, driver, approver, &mut RepeatGuard::new(), &options)
}

/// The person's say, asked in whatever way the surface has (a prompt on the terminal, a button in the bar).
pub trait Ask {
    /// `what` says the step in words; `hand` is true when it could cost something or the control is unnamed.
    fn ask(&mut self, what: &str, hand: bool) -> bool;
}

struct Person<'a>(&'a mut dyn Ask);

impl Approver for Person<'_> {
    fn approve(
        &mut self,
        step: &Step,
        cost: Option<vivianne_pointer::cost::Cost>,
        hand: bool,
    ) -> bool {
        let what = match (&step.text, cost) {
            (Some(text), Some(cost)) => format!("{:?} {text:?} ({cost:?})", step.action),
            (Some(text), None) => format!("{:?} {text:?}", step.action),
            (None, Some(cost)) => format!("{:?} ({cost:?})", step.action),
            (None, None) => format!("{:?}", step.action),
        };
        self.0.ask(&what, hand)
    }
}

/// What a person typed: JSON steps, or a plain command ("open chrome then press ctrl+l"), or, with `eyes`, anything
/// else, which a model does by looking at the screen. Asks them about each step that needs it.
fn typed(
    text: &str,
    driver: &mut dyn Driver,
    apps: &dyn Apps,
    platform: Platform,
    ask: &mut dyn Ask,
    eyes: Option<&mut dyn Eyes>,
) -> Result<String, String> {
    let text = text.trim();
    let steps = if text.starts_with('{') || text.starts_with('[') {
        step::parse(text, apps).map_err(|e| e.to_string())?
    } else if let Some(steps) = vivianne_pointer::local::command(text, apps) {
        steps
    } else if let Some(eyes) = eyes {
        let out =
            vivianne_pointer::vision::task(text, driver, eyes, &mut Person(ask), apps, platform);
        return match (out.answer, out.stopped) {
            (Some(answer), _) => Ok(format!(
                "{answer} ({} steps, {} looks)",
                out.steps_run, out.rounds
            )),
            (None, why) => Err(format!(
                "{} ({} steps, {} looks)",
                why.unwrap_or_default(),
                out.steps_run,
                out.rounds
            )),
        };
    } else {
        return Err("That needs the screen read by a model; plain commands are open, press, type, scroll, click and wait.".to_owned());
    };
    let report = run_steps(&steps, driver, &mut Person(ask), platform);
    match report.stopped {
        None => Ok(format!("{} of {} steps ran.", report.done, steps.len())),
        Some(why) => Err(format!(
            "{} of {} steps ran. {why}.",
            report.done,
            steps.len()
        )),
    }
}

/// Runs what a person typed on this computer.
///
/// # Errors
/// Why it did not (all of it): not a command and no model to read the screen, a step refused, the person took over, or no driver on this system.
pub fn command(
    text: &str,
    ask: &mut dyn Ask,
    eyes: Option<&mut dyn Eyes>,
) -> Result<String, String> {
    #[cfg(windows)]
    {
        typed(
            text,
            &mut vivianne_pointer_win::win::WindowsDriver::new(),
            &vivianne_pointer_win::apps::WindowsApps,
            Platform::Windows,
            ask,
            eyes,
        )
    }
    #[cfg(not(windows))]
    {
        let _ = (text, ask, eyes);
        Err("Acting on the screen is not available on this system yet.".to_owned())
    }
}

#[async_trait]
impl Tool for DesktopSteps {
    fn name(&self) -> &str {
        NAME
    }

    fn definition(&self) -> Option<Value> {
        crate::computer::enabled()
            .then(|| json!({"name": NAME, "description": DESCRIPTION, "parameters": parameters()}))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        if !crate::computer::enabled() {
            return ToolResult::error("Computer use is off. The person turns it on in settings.");
        }
        let args = args.clone();
        // The mouse and keyboard calls block, with short sleeps between them.
        tokio::task::spawn_blocking(move || run_here(&args))
            .await
            .unwrap_or_else(|_| ToolResult::error("desktop_steps stopped unexpectedly"))
    }
}

#[cfg(windows)]
fn run_here(args: &Value) -> ToolResult {
    batch(
        args,
        &mut vivianne_pointer_win::win::WindowsDriver::new(),
        &vivianne_pointer_win::apps::WindowsApps,
        Platform::Windows,
    )
}

#[cfg(not(windows))]
fn run_here(_args: &Value) -> ToolResult {
    let _ = (
        batch as fn(&Value, &mut dyn Driver, &dyn Apps, Platform) -> ToolResult,
        NoApps,
    );
    ToolResult::error("desktop_steps is not available on this system yet.")
}

/// Looks at the screen.
#[derive(Debug, Default)]
pub struct DesktopLook;

/// The tool's name.
pub const LOOK: &str = "desktop_look";

const LOOK_DESCRIPTION: &str = "Look at the screen: you are shown a small picture of it next. Use it before acting with desktop_steps, and after, to see the result. The picture is sent to your provider and kept nowhere else.";

/// Takes the picture and leaves it for the agent loop; says what it is in words.
fn look_with(driver: &mut dyn Driver) -> ToolResult {
    match driver.screenshot() {
        Some(shot) => {
            let caption = format!("The screen, {}x{}.", shot.width, shot.height);
            crate::pictures::leave(crate::pictures::Picture {
                media_type: shot.media_type,
                bytes: shot.bytes,
                caption: caption.clone(),
            });
            ToolResult::ok(format!("{caption} The picture follows."))
        }
        None => ToolResult::error("The screen could not be captured."),
    }
}

#[async_trait]
impl Tool for DesktopLook {
    fn name(&self) -> &str {
        LOOK
    }

    fn definition(&self) -> Option<Value> {
        crate::computer::enabled().then(|| {
            json!({"name": LOOK, "description": LOOK_DESCRIPTION, "parameters": {"type": "object", "properties": {}}})
        })
    }

    async fn execute(&self, _args: &Value, _cwd: &str) -> ToolResult {
        if !crate::computer::enabled() {
            return ToolResult::error("Computer use is off. The person turns it on in settings.");
        }
        tokio::task::spawn_blocking(look_here)
            .await
            .unwrap_or_else(|_| ToolResult::error("desktop_look stopped unexpectedly"))
    }
}

#[cfg(windows)]
fn look_here() -> ToolResult {
    look_with(&mut vivianne_pointer_win::win::WindowsDriver::new())
}

#[cfg(not(windows))]
fn look_here() -> ToolResult {
    ToolResult::error("desktop_look is not available on this system yet.")
}

/// Makes the command bar window and takes `chord` from every program; what the person does in it arrives on `events`.
/// Dropping the result closes the bar.
///
/// # Errors
/// The chord is not a shortcut, another program holds it, or this system has no bar yet.
pub fn bar(
    chord: &str,
    events: std::sync::mpsc::Sender<Event>,
) -> Result<std::sync::Arc<dyn Surface>, String> {
    #[cfg(windows)]
    {
        Ok(std::sync::Arc::new(vivianne_pointer_win::bar::Bar::start(
            chord, events,
        )?))
    }
    #[cfg(not(windows))]
    {
        let _ = (chord, events);
        Err("The command bar is not available on this system yet.".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vivianne_pointer::exec::Button;
    use vivianne_pointer::screen::Bounds;

    #[derive(Default)]
    struct Fake {
        calls: Vec<String>,
        item: Option<String>,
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
            self.item.clone()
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
            Some(Shot {
                width: 1,
                height: 1,
                media_type: "image/jpeg".into(),
                bytes: vec![0],
            })
        }
        fn look(&mut self) {}
        fn changed(&mut self) -> bool {
            true
        }
    }

    fn run(args: &Value, fake: &mut Fake) -> ToolResult {
        batch(args, fake, &NoApps, Platform::Windows)
    }

    #[test]
    fn a_named_click_runs_and_is_reported() {
        let mut fake = Fake {
            item: Some("Save".into()),
            ..Fake::default()
        };
        let result = run(
            &json!({"steps": [{"action": "click", "effect": "none", "x": 500, "y": 500}]}),
            &mut fake,
        );
        assert!(!result.is_error, "{}", result.content);
        assert_eq!(result.content, "1 of 1 steps ran.");
        assert_eq!(fake.calls, ["click 500,500"]);
    }

    #[test]
    fn a_costly_step_is_left_for_the_person_and_nothing_runs() {
        let mut fake = Fake {
            item: Some("Delete account".into()),
            ..Fake::default()
        };
        let result = run(
            &json!({"steps": [{"action": "click", "effect": "delete", "x": 1, "y": 1}]}),
            &mut fake,
        );
        assert!(
            result.content.contains("needs the person's own hand"),
            "{}",
            result.content
        );
        assert!(fake.calls.is_empty());
    }

    #[test]
    fn a_bad_batch_is_an_error_the_model_can_read() {
        let mut fake = Fake::default();
        let result = run(
            &json!({"steps": [{"action": "click", "effect": "none"}, {"action": "open", "effect": "none", "text": "regedit"}]}),
            &mut fake,
        );
        assert!(result.is_error);
        assert!(
            result.content.starts_with("desktop_steps:"),
            "{}",
            result.content
        );
        assert!(fake.calls.is_empty());
    }

    #[test]
    fn the_schema_names_every_action_the_parser_takes() {
        let schema = parameters();
        let listed = schema["properties"]["steps"]["items"]["properties"]["action"]["enum"]
            .as_array()
            .map_or(0, Vec::len);
        assert_eq!(listed, 9);
    }

    struct Says {
        yes: bool,
        asked: Vec<(String, bool)>,
    }

    impl Ask for Says {
        fn ask(&mut self, what: &str, hand: bool) -> bool {
            self.asked.push((what.to_owned(), hand));
            self.yes
        }
    }

    struct Chrome;
    impl Apps for Chrome {
        fn resolve(&self, name: &str) -> Option<String> {
            (name == "chrome").then(|| name.to_owned())
        }
    }

    #[test]
    fn a_person_types_a_plain_command_and_a_safe_one_runs_without_asking() {
        let mut fake = Fake::default();
        let mut says = Says {
            yes: true,
            asked: Vec::new(),
        };
        let out = typed(
            "open chrome then press ctrl+l",
            &mut fake,
            &Chrome,
            Platform::Windows,
            &mut says,
            None,
        );
        assert_eq!(out, Ok("2 of 2 steps ran.".to_owned()));
        assert_eq!(fake.calls, ["open chrome", "press ctrl+l"]);
        assert!(says.asked.is_empty(), "{:?}", says.asked);
    }

    #[test]
    fn a_step_that_could_cost_is_put_to_the_person_and_no_stops_it() {
        let mut fake = Fake::default();
        let mut says = Says {
            yes: false,
            asked: Vec::new(),
        };
        let out = typed(
            "press enter",
            &mut fake,
            &Chrome,
            Platform::Windows,
            &mut says,
            None,
        );
        assert!(out.is_err());
        assert_eq!(says.asked.len(), 1);
        assert!(
            says.asked[0].1,
            "an Enter with no known app is the person's call"
        );
        assert!(fake.calls.is_empty());
        let mut yes = Says {
            yes: true,
            asked: Vec::new(),
        };
        assert!(
            typed(
                "press enter",
                &mut fake,
                &Chrome,
                Platform::Windows,
                &mut yes,
                None
            )
            .is_ok()
        );
        assert_eq!(fake.calls, ["press enter"]);
    }

    struct Sees;
    impl Eyes for Sees {
        fn look(&mut self, _: &str, _: &Shot) -> Result<String, String> {
            Ok(r#"{"answer":"I saw it"}"#.to_owned())
        }
    }

    #[test]
    fn with_a_model_a_request_that_needs_eyes_is_answered() {
        let mut fake = Fake::default();
        let mut says = Says {
            yes: true,
            asked: Vec::new(),
        };
        let out = typed(
            "what is on screen",
            &mut fake,
            &Chrome,
            Platform::Windows,
            &mut says,
            Some(&mut Sees),
        );
        assert_eq!(out, Ok("I saw it (0 steps, 1 looks)".to_owned()));
    }

    #[test]
    fn a_request_that_needs_eyes_says_so() {
        let mut fake = Fake::default();
        let mut says = Says {
            yes: true,
            asked: Vec::new(),
        };
        let out = typed(
            "click the save button",
            &mut fake,
            &Chrome,
            Platform::Windows,
            &mut says,
            None,
        );
        assert!(out.is_err_and(|e| e.contains("model")));
        assert!(fake.calls.is_empty());
    }

    #[test]
    fn json_steps_work_for_a_person_too() {
        let mut fake = Fake {
            item: Some("OK".into()),
            ..Fake::default()
        };
        let mut says = Says {
            yes: true,
            asked: Vec::new(),
        };
        let text = r#"{"steps":[{"action":"click","effect":"none","x":10,"y":20}]}"#;
        assert!(typed(text, &mut fake, &Chrome, Platform::Windows, &mut says, None).is_ok());
        assert_eq!(fake.calls, ["click 10,20"]);
    }

    #[test]
    fn looking_leaves_the_picture_and_says_its_size() {
        let _turn = crate::pictures::TURN
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _ = crate::pictures::take();
        let result = look_with(&mut Fake::default());
        assert!(
            !result.is_error && result.content.contains("1x1"),
            "{}",
            result.content
        );
        let left = crate::pictures::take();
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].bytes, vec![0]);
    }
}
