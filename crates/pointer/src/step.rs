//! The steps a model asks for in one batch, and the checks before any of them runs.

use serde_json::Value;

pub const MAX_STEPS: usize = 8;
pub const MAX_TEXT: usize = 5_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Open,
    Move,
    Click,
    DoubleClick,
    RightClick,
    Scroll,
    Press,
    Type,
    Label,
    Boxed,
    Line,
    CopyRegion,
    Record,
    Wait,
}

/// What a step itself causes, as the model says it. It can only add a question for the person, never remove one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    None,
    Pay,
    Delete,
    Run,
    Send,
    Move,
    Agree,
}

/// Positions and sizes are on a 0 to 1000 grid on each axis.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub action: Action,
    pub effect: Option<Effect>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub text: Option<String>,
    pub dy: Option<i64>,
    pub seconds: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StepError {
    #[error("not JSON")]
    NotJson,
    #[error("expected 1 to {MAX_STEPS} actions")]
    Count,
    #[error("unsupported action")]
    Action,
    #[error("invalid text")]
    Text,
    #[error("unsupported app")]
    App,
    #[error("unsupported shortcut")]
    Shortcut,
    #[error("invalid scroll amount")]
    Scroll,
    #[error("record 1 to 15 seconds")]
    Record,
    #[error("invalid position")]
    Position,
    #[error("invalid region")]
    Region,
    #[error("unknown effect")]
    Effect,
}

/// The apps `open` may start, by name. Windows adds the ones it finds installed.
pub trait Apps {
    /// The listed name for what the model wrote (aliases and `.app` resolved), if there is one.
    fn resolve(&self, name: &str) -> Option<String>;
}

/// Read and check a batch: `{"steps":[...]}` or the bare array. `open` steps come back with their resolved app name.
pub fn parse(json: &str, apps: &dyn Apps) -> Result<Vec<Step>, StepError> {
    let value: Value = serde_json::from_str(json).map_err(|_| StepError::NotJson)?;
    let list = value
        .get("steps")
        .unwrap_or(&value)
        .as_array()
        .ok_or(StepError::Count)?;
    if list.is_empty() || list.len() > MAX_STEPS {
        return Err(StepError::Count);
    }
    list.iter().map(|raw| step(raw, apps)).collect()
}

fn action(name: &str) -> Option<Action> {
    Some(match name {
        "open" => Action::Open,
        "move" => Action::Move,
        "click" => Action::Click,
        "double_click" => Action::DoubleClick,
        "right_click" => Action::RightClick,
        "scroll" => Action::Scroll,
        "press" => Action::Press,
        "type" => Action::Type,
        "label" => Action::Label,
        "box" => Action::Boxed,
        "line" => Action::Line,
        "copy_region" => Action::CopyRegion,
        "record" => Action::Record,
        "wait" => Action::Wait,
        _ => return None,
    })
}

fn effect(name: &str) -> Option<Effect> {
    Some(match name {
        "none" => Effect::None,
        "pay" => Effect::Pay,
        "delete" => Effect::Delete,
        "run" => Effect::Run,
        "send" => Effect::Send,
        "move" => Effect::Move,
        "agree" => Effect::Agree,
        _ => return None,
    })
}

/// A number the model wrote as a whole number (`100` or `100.0`).
fn whole(value: &Value) -> Option<i64> {
    let n = value.as_f64()?;
    #[allow(clippy::cast_possible_truncation)]
    (n.is_finite() && n.fract() == 0.0 && n.abs() < 1e15).then_some(n as i64)
}

fn step(raw: &Value, apps: &dyn Apps) -> Result<Step, StepError> {
    let action = raw
        .get("action")
        .and_then(Value::as_str)
        .and_then(action)
        .ok_or(StepError::Action)?;
    let effect = match raw.get("effect") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().and_then(effect).ok_or(StepError::Effect)?),
    };
    let number = |key: &str| raw.get(key).and_then(Value::as_f64);
    let mut step = Step {
        action,
        effect,
        x: number("x"),
        y: number("y"),
        w: number("w"),
        h: number("h"),
        text: raw.get("text").and_then(Value::as_str).map(str::to_owned),
        dy: raw.get("dy").and_then(whole),
        seconds: raw.get("seconds").and_then(whole),
    };
    if matches!(
        action,
        Action::Open | Action::Type | Action::Press | Action::Label
    ) {
        match &step.text {
            Some(t) if !t.is_empty() && t.chars().count() <= MAX_TEXT => {}
            _ => return Err(StepError::Text),
        }
    }
    match action {
        Action::Open => {
            step.text = Some(
                apps.resolve(step.text.as_deref().unwrap_or_default())
                    .ok_or(StepError::App)?,
            );
        }
        Action::Press => {
            step.text = Some(
                crate::chord::normalize(step.text.as_deref().unwrap_or_default())
                    .ok_or(StepError::Shortcut)?,
            );
        }
        Action::Scroll if step.dy.is_none_or(|dy| dy.abs() > 3000) => {
            return Err(StepError::Scroll);
        }
        Action::Record if step.seconds.is_none_or(|s| !(1..=15).contains(&s)) => {
            return Err(StepError::Record);
        }
        _ => {}
    }
    let positioned = matches!(
        action,
        Action::Move | Action::Label | Action::Line | Action::Boxed | Action::CopyRegion
    ) || raw.get("x").is_some()
        || raw.get("y").is_some();
    let on_grid = |n: Option<f64>| n.is_some_and(|n| n.is_finite() && (0.0..=1000.0).contains(&n));
    if positioned && !(on_grid(step.x) && on_grid(step.y)) {
        return Err(StepError::Position);
    }
    if matches!(action, Action::Line | Action::Boxed | Action::CopyRegion) {
        let (x, y) = (step.x.unwrap_or_default(), step.y.unwrap_or_default());
        let inside = matches!((step.w, step.h), (Some(w), Some(h)) if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 && x + w <= 1000.0 && y + h <= 1000.0);
        if !inside {
            return Err(StepError::Region);
        }
    }
    Ok(step)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Listed;
    impl Apps for Listed {
        fn resolve(&self, name: &str) -> Option<String> {
            let name = name.trim().to_lowercase();
            let name = name.strip_suffix(".app").unwrap_or(&name);
            let name = if name == "google chrome" {
                "chrome"
            } else {
                name
            };
            ["chrome", "notepad", "downloads"]
                .contains(&name)
                .then(|| name.to_owned())
        }
    }

    fn ok(steps: &str) -> Vec<Step> {
        parse(&format!(r#"{{"steps":{steps}}}"#), &Listed).expect("valid")
    }

    fn err(steps: &str) -> StepError {
        parse(&format!(r#"{{"steps":{steps}}}"#), &Listed).expect_err("invalid")
    }

    #[test]
    fn a_click_with_a_position_and_an_effect_reads_through() {
        let steps = ok(r#"[{"action":"click","x":500,"y":250.5,"effect":"none"}]"#);
        assert_eq!(steps.len(), 1);
        assert_eq!(
            (steps[0].action, steps[0].effect),
            (Action::Click, Some(Effect::None))
        );
        assert_eq!((steps[0].x, steps[0].y), (Some(500.0), Some(250.5)));
    }

    #[test]
    fn the_bare_array_and_the_wrapped_object_both_read() {
        assert_eq!(
            parse(r#"[{"action":"wait"}]"#, &Listed)
                .expect("valid")
                .len(),
            1
        );
        assert_eq!(parse("nope", &Listed), Err(StepError::NotJson));
        assert_eq!(parse(r#"{"steps":"x"}"#, &Listed), Err(StepError::Count));
    }

    #[test]
    fn one_to_eight_steps() {
        assert_eq!(err("[]"), StepError::Count);
        let nine = [r#"{"action":"wait"}"#; 9].join(",");
        assert_eq!(err(&format!("[{nine}]")), StepError::Count);
        let eight = [r#"{"action":"wait"}"#; 8].join(",");
        assert_eq!(ok(&format!("[{eight}]")).len(), 8);
    }

    #[test]
    fn unknown_actions_and_effects_are_refused() {
        assert_eq!(err(r#"[{"action":"format_disk"}]"#), StepError::Action);
        assert_eq!(
            err(r#"[{"action":"click","effect":"explode"}]"#),
            StepError::Effect
        );
        assert_eq!(err(r"[42]"), StepError::Action);
    }

    #[test]
    fn text_is_needed_for_open_type_press_and_label_and_is_capped() {
        for action in ["open", "type", "press", "label"] {
            assert_eq!(
                err(&format!(r#"[{{"action":"{action}"}}]"#)),
                StepError::Text,
                "{action}"
            );
            assert_eq!(
                err(&format!(r#"[{{"action":"{action}","text":""}}]"#)),
                StepError::Text,
                "{action}"
            );
        }
        let long = "a".repeat(MAX_TEXT + 1);
        assert_eq!(
            err(&format!(r#"[{{"action":"type","text":"{long}"}}]"#)),
            StepError::Text
        );
        let fits = "a".repeat(MAX_TEXT);
        assert_eq!(
            ok(&format!(r#"[{{"action":"type","text":"{fits}"}}]"#)).len(),
            1
        );
    }

    #[test]
    fn open_resolves_a_listed_app_and_refuses_the_rest() {
        let steps = ok(r#"[{"action":"open","text":"Google Chrome.app"}]"#);
        assert_eq!(steps[0].text.as_deref(), Some("chrome"));
        assert_eq!(
            err(r#"[{"action":"open","text":"regedit"}]"#),
            StepError::App
        );
    }

    #[test]
    fn press_is_normalised_and_must_be_a_plain_chord() {
        let steps = ok(r#"[{"action":"press","text":"Control + C"}]"#);
        assert_eq!(steps[0].text.as_deref(), Some("ctrl+c"));
        assert_eq!(
            err(r#"[{"action":"press","text":"ctrl+alt+delete+x"}]"#),
            StepError::Shortcut
        );
    }

    #[test]
    fn scroll_is_a_whole_number_within_3000_and_record_is_1_to_15_seconds() {
        assert_eq!(ok(r#"[{"action":"scroll","dy":-3000}]"#)[0].dy, Some(-3000));
        assert_eq!(err(r#"[{"action":"scroll","dy":3001}]"#), StepError::Scroll);
        assert_eq!(err(r#"[{"action":"scroll","dy":1.5}]"#), StepError::Scroll);
        assert_eq!(err(r#"[{"action":"scroll"}]"#), StepError::Scroll);
        assert_eq!(
            err(r#"[{"action":"record","seconds":0}]"#),
            StepError::Record
        );
        assert_eq!(
            err(r#"[{"action":"record","seconds":16}]"#),
            StepError::Record
        );
        assert_eq!(ok(r#"[{"action":"record","seconds":15}]"#).len(), 1);
    }

    #[test]
    fn positions_are_on_the_1000_grid_and_both_axes_come_together() {
        assert_eq!(ok(r#"[{"action":"click"}]"#).len(), 1);
        assert_eq!(
            err(r#"[{"action":"click","x":1001,"y":5}]"#),
            StepError::Position
        );
        assert_eq!(
            err(r#"[{"action":"click","x":-1,"y":5}]"#),
            StepError::Position
        );
        assert_eq!(err(r#"[{"action":"click","x":5}]"#), StepError::Position);
        assert_eq!(err(r#"[{"action":"move"}]"#), StepError::Position);
        assert_eq!(
            err(r#"[{"action":"label","text":"x"}]"#),
            StepError::Position
        );
    }

    #[test]
    fn regions_need_a_size_and_must_stay_on_the_screen() {
        assert_eq!(
            ok(r#"[{"action":"box","x":100,"y":100,"w":900,"h":900}]"#).len(),
            1
        );
        assert_eq!(
            err(r#"[{"action":"box","x":100,"y":100,"w":901,"h":10}]"#),
            StepError::Region
        );
        assert_eq!(
            err(r#"[{"action":"line","x":0,"y":0,"w":0,"h":10}]"#),
            StepError::Region
        );
        assert_eq!(
            err(r#"[{"action":"copy_region","x":0,"y":0}]"#),
            StepError::Region
        );
    }
}
