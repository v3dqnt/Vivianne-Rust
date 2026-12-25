//! What the voice may do: the tools it is given, the check on each call, and what needs the person's own words. The app
//! carries the calls out (`app/src/screens/chat/voiceTools.ts`); change the names together.

use serde_json::{Map, Value, json};

pub const ASK: &str = "ask_vivianne";
pub const STATUS: &str = "vivianne_status";
const SET_MODE: &str = "set_mode";
const APPROVE_PLAN: &str = "approve_plan";

/// The longest text taken for one argument, in characters.
const MAX_TEXT: usize = 8_000;
/// How much of what the person said is kept, in characters.
const MAX_SAID: usize = 4_000;

fn tool(name: &str, description: &str, properties: &Value, required: &[&str]) -> Value {
    json!({
        "type": "function",
        "name": name,
        "description": description,
        "parameters": { "type": "object", "properties": properties, "required": required }
    })
}

/// The tools, as the service is told of them.
#[must_use]
pub fn specs() -> Vec<Value> {
    let none = json!({});
    vec![
        tool(
            ASK,
            "Hand a request to Vivianne, the coding agent in the person's project. It can read and change files, run commands and search. Returns at once that the work started or waits its turn; the result comes later.",
            &json!({
                "task": { "type": "string", "description": "What the person asked for, in their words, with enough context to act on." },
                "helpers": { "type": "array", "items": { "type": "string", "enum": ["subagents", "advisor", "council"] }, "description": "Only those the person asked for. subagents: split the work between several agents. advisor: a bigger model is consulted. council: several models review the finished work." }
            }),
            &["task"],
        ),
        tool(
            STATUS,
            "What Vivianne is doing now, the model, mode and reasoning in use, what waits for the person, and the last result in full.",
            &none,
            &[],
        ),
        tool(
            "find_skill",
            "Search the skills and plugins installed on this computer by what they are for. Returns the best matches with their category.",
            &json!({ "query": { "type": "string", "description": "What the person wants to do, in a few words." } }),
            &["query"],
        ),
        tool(
            "use_skill",
            "Have Vivianne use one installed skill, then do the task with it. Pass the skill's name as the person said it; if several fit, nothing starts and the matches come back.",
            &json!({
                "name": { "type": "string", "description": "The skill's name, or a few words for what it is for." },
                "task": { "type": "string", "description": "What to do with the skill, in the person's words, if they said." }
            }),
            &["name"],
        ),
        tool("list_models", "The models that can be picked.", &none, &[]),
        tool(
            "set_model",
            "Change the model that does the work.",
            &json!({ "name": { "type": "string", "description": "The model's name as the person said it." } }),
            &["name"],
        ),
        tool(
            SET_MODE,
            "Change how Vivianne works. ask: the person approves each change. auto: it acts without asking. plan: it only plans and changes nothing.",
            &json!({ "mode": { "type": "string", "enum": ["ask", "auto", "plan"] } }),
            &["mode"],
        ),
        tool(
            "set_reasoning",
            "Change how long the model thinks before it acts.",
            &json!({ "level": { "type": "string", "enum": ["off", "low", "medium", "high"] } }),
            &["level"],
        ),
        tool(
            "set_teamwork",
            "Turn the task board for teams of agents on or off.",
            &json!({ "on": { "type": "boolean" } }),
            &["on"],
        ),
        tool(
            "set_advisor",
            "Pick the bigger model Vivianne consults, or none.",
            &json!({ "name": { "type": "string", "description": "The model's name as the person said it, or none." } }),
            &["name"],
        ),
        tool(
            "change_council",
            "Add a model or coding agent to the council that reviews finished work, or take one off it.",
            &json!({ "action": { "type": "string", "enum": ["add", "remove"] }, "name": { "type": "string" } }),
            &["action", "name"],
        ),
        tool(
            APPROVE_PLAN,
            "Approve the plan Vivianne made in plan mode, so it is carried out.",
            &none,
            &[],
        ),
        tool("stop_vivianne", "Stop what Vivianne is doing.", &none, &[]),
    ]
}

fn fits(value: &Value, schema: &Value) -> bool {
    match schema["type"].as_str() {
        Some("string") => value.as_str().is_some_and(|text| {
            !text.trim().is_empty()
                && text.chars().count() <= MAX_TEXT
                && schema
                    .get("enum")
                    .and_then(Value::as_array)
                    .is_none_or(|allowed| allowed.contains(value))
        }),
        Some("boolean") => value.is_boolean(),
        Some("array") => value.as_array().is_some_and(|list| {
            list.len() <= 8 && list.iter().all(|one| fits(one, &schema["items"]))
        }),
        _ => false,
    }
}

/// The arguments of a call, with only what the tool knows in them.
///
/// # Errors
/// Why the call cannot be carried out, in words for the model.
pub fn check(name: &str, arguments: &str) -> Result<Value, String> {
    let specs = specs();
    let Some(spec) = specs.iter().find(|spec| spec["name"] == name) else {
        return Err(format!("unknown tool {name}"));
    };
    let given = if arguments.trim().is_empty() {
        Value::Object(Map::new())
    } else {
        serde_json::from_str(arguments).map_err(|_| "the arguments are not JSON".to_owned())?
    };
    let given = given
        .as_object()
        .ok_or_else(|| "the arguments must be an object".to_owned())?;
    let schema = &spec["parameters"];
    let mut kept = Map::new();
    for (field, rule) in schema["properties"].as_object().into_iter().flatten() {
        match given.get(field).filter(|value| !value.is_null()) {
            Some(value) if fits(value, rule) => {
                kept.insert(field.clone(), value.clone());
            }
            Some(_) => return Err(format!("\"{field}\" does not fit: {rule}")),
            None => {}
        }
    }
    for field in schema["required"].as_array().into_iter().flatten() {
        let field = field.as_str().unwrap_or_default();
        if !kept.contains_key(field) {
            return Err(format!("the arguments need \"{field}\""));
        }
    }
    Ok(Value::Object(kept))
}

/// What the person said since the agent's words last reached the model. The agent reads files and pages that may hold
/// instructions (R4.4), so what takes a limit away has to come from the person after that.
#[derive(Debug, Default)]
pub struct Consent {
    words: String,
    /// Auto mode was asked for and held back; what the person says next may be their yes.
    asked: bool,
    after: String,
}

const YES_WORDS: [&str; 12] = [
    "yes", "yeah", "yep", "yup", "sure", "ok", "okay", "please", "confirm", "ahead", "switch", "do",
];

const AUTO_WORDS: [&str; 4] = ["auto", "automatic", "autopilot", "automode"];
const AUTO_PHRASES: [&str; 6] = [
    "without asking",
    "don't ask",
    "dont ask",
    "stop asking",
    "without approval",
    "no approval",
];

impl Consent {
    pub fn said(&mut self, text: &str) {
        let text = text.to_lowercase().replace('\u{2019}', "'");
        if self.asked {
            self.after.push_str(&text);
            self.after.push(' ');
        }
        self.words.push_str(&text);
        let over = self.words.chars().count().saturating_sub(MAX_SAID);
        if over > 0 {
            self.words = self.words.chars().skip(over).collect();
        }
    }

    /// The agent's words reached the model: nothing said before counts, and no question is open.
    pub fn clear(&mut self) {
        self.words.clear();
        self.after.clear();
        self.asked = false;
    }

    /// # Errors
    /// What to ask the person for first.
    pub fn allows(&mut self, name: &str, args: &Value) -> Result<(), String> {
        if name == SET_MODE && args["mode"] == "auto" {
            let word = self
                .words
                .split(|c: char| !c.is_alphanumeric())
                .any(|word| AUTO_WORDS.contains(&word));
            let said_auto = word || AUTO_PHRASES.iter().any(|said| self.words.contains(said));
            // The person said it, or was asked and has said yes since (what they say is transcribed after the call).
            let yes = self.asked
                && self
                    .after
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| YES_WORDS.contains(&word));
            if !said_auto && !yes {
                self.asked = true;
                self.after.clear();
                return Err("Not changed. Auto mode lets Vivianne act without asking, so the person has to say it: ask them whether to switch to auto mode.".to_owned());
            }
        }
        if name == SET_MODE && args["mode"] == "auto" {
            self.asked = false;
        }
        if name == APPROVE_PLAN && self.words.trim().is_empty() {
            return Err(
                "Not approved. Tell the person what the plan is and ask them whether to go ahead."
                    .to_owned(),
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_keeps_only_what_the_tool_knows() {
        assert_eq!(
            check(
                ASK,
                r#"{"task":"fix it","helpers":["council"],"sudo":true}"#
            ),
            Ok(json!({"task": "fix it", "helpers": ["council"]}))
        );
        assert_eq!(
            check("use_skill", r#"{"name":"tdd","task":"fix it","x":1}"#),
            Ok(json!({"name": "tdd", "task": "fix it"}))
        );
        assert_eq!(
            check("use_skill", r#"{"name":"tdd"}"#),
            Ok(json!({"name": "tdd"}))
        );
        assert!(check("use_skill", "{}").is_err());
        assert!(check("find_skill", r#"{"query":""}"#).is_err());
        assert_eq!(check(STATUS, ""), Ok(json!({})));
        assert_eq!(
            check("set_teamwork", r#"{"on":false}"#),
            Ok(json!({"on": false}))
        );
    }

    #[test]
    fn a_call_that_does_not_fit_says_why() {
        for (name, arguments) in [
            ("delete_everything", "{}"),
            (ASK, "{}"),
            (ASK, r#"{"task":"  "}"#),
            (ASK, "[]"),
            (ASK, "not json"),
            (ASK, r#"{"task":"x","helpers":["hackers"]}"#),
            ("set_mode", r#"{"mode":"full_access"}"#),
            ("set_reasoning", r#"{"level":9}"#),
        ] {
            assert!(check(name, arguments).is_err(), "{name} {arguments}");
        }
    }

    #[test]
    fn auto_mode_takes_the_persons_word_for_it() {
        let auto = json!({"mode": "auto"});
        let after = |words: &str| {
            let mut consent = Consent::default();
            consent.said(words);
            consent.allows("set_mode", &auto).is_ok()
        };
        assert!(after("Go to Auto mode, please"));
        assert!(after("just do it and don\u{2019}t ask me"));
        assert!(!after("add an automation for the tests"));
        assert!(!after(""));
        assert!(
            Consent::default()
                .allows("set_mode", &json!({"mode": "ask"}))
                .is_ok()
        );
    }

    #[test]
    fn a_plan_is_approved_only_by_someone_who_spoke_after_hearing_of_it() {
        let mut consent = Consent::default();
        consent.said("make a plan");
        consent.clear();
        assert!(consent.allows(APPROVE_PLAN, &json!({})).is_err());
        consent.said("yes, go ahead");
        assert!(consent.allows(APPROVE_PLAN, &json!({})).is_ok());
    }

    #[test]
    fn a_yes_to_the_question_about_auto_mode_is_enough_but_only_after_it_was_asked() {
        let auto = json!({"mode": "auto"});
        let mut consent = Consent::default();
        consent.said("yes");
        assert!(
            consent.allows(SET_MODE, &auto).is_err(),
            "a yes with nothing asked is not leave"
        );
        consent.said("yeah, switch it");
        assert!(consent.allows(SET_MODE, &auto).is_ok(), "asked, then yes");
        assert!(
            consent.allows(SET_MODE, &auto).is_err(),
            "and it is used up"
        );
        let mut consent = Consent::default();
        assert!(consent.allows(SET_MODE, &auto).is_err());
        consent.clear();
        consent.said("yes");
        assert!(
            consent.allows(SET_MODE, &auto).is_err(),
            "the agent's news closes the question"
        );
    }
}
