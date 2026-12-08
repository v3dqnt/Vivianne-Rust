//! What to do when a model call fails, one rule for each kind of failure: how many times to try again on the same
//! model, how long to wait, and then whether to stop, go on to the fallback models, or go to models picked for that
//! kind of failure. Kept in `settings.json` under `failureRules`; one that is missing is at its default, which is what
//! the app did before there were rules. The run's own use of them is `vivianne_runtime::resilience`.

use std::time::Duration;

use serde::Serialize;
use serde_json::{Value, json};
use vivianne_providers::env;
use vivianne_runtime::resilience::{MAX_RETRIES, Rule, Rules, Scenario, Then, WAIT_RANGE};

use super::reliability::{FallbackModel, parse_fallback};

const KEY: &str = "failureRules";
const MOST_MODELS: usize = 6;

/// Where a failure goes after its retries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Goes {
    Stop,
    Fallbacks,
    Models,
}

impl Goes {
    fn id(self) -> &'static str {
        match self {
            Self::Stop => "stop",
            Self::Fallbacks => "fallbacks",
            Self::Models => "models",
        }
    }

    fn from_id(id: &str) -> Option<Self> {
        [Self::Stop, Self::Fallbacks, Self::Models]
            .into_iter()
            .find(|goes| goes.id() == id)
    }
}

/// One rule as the settings page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleView {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub retries: u32,
    /// Seconds before the first retry; each next one waits twice as long.
    pub wait: u32,
    /// `stop`, `fallbacks` or `models`.
    pub then: String,
    /// The models for `models`, in order.
    pub models: Vec<FallbackModel>,
    pub max_retries: u32,
    pub min_wait: u32,
    pub max_wait: u32,
}

fn words(scenario: Scenario) -> (&'static str, &'static str) {
    match scenario {
        Scenario::Overloaded => (
            "The model is overloaded",
            "A rate limit, a busy provider, a server error.",
        ),
        Scenario::ConnectionLost => (
            "The connection is lost",
            "It dropped while the model was answering.",
        ),
        Scenario::Timeout => ("It takes too long", "The model did not answer in time."),
        Scenario::NoConnection => (
            "There is no connection",
            "Nothing could be reached: no network, or a refused connection.",
        ),
        Scenario::Quota => (
            "The quota or credit is used up",
            "Waiting does not help; another model or key might.",
        ),
        Scenario::Key => (
            "The key is refused",
            "A wrong or revoked key, or a provider that is not set up.",
        ),
        Scenario::Other => ("Anything else", "A bad request fails on every model."),
    }
}

#[derive(Debug, Clone)]
struct Stored {
    retries: u32,
    wait: u32,
    then: Goes,
    models: Vec<FallbackModel>,
}

/// What a kind of failure did before there were rules. `retrying` is the old switch, which said whether passing
/// failures were tried again at all.
fn default_rule(scenario: Scenario, retrying: bool) -> Stored {
    let passing = matches!(
        scenario,
        Scenario::Overloaded
            | Scenario::ConnectionLost
            | Scenario::Timeout
            | Scenario::NoConnection
    );
    Stored {
        retries: if passing && retrying { 3 } else { 0 },
        wait: 1,
        then: Goes::Fallbacks,
        models: Vec::new(),
    }
}

fn stored_rule(settings: &Value, scenario: Scenario) -> Stored {
    let mut rule = default_rule(scenario, env::auto_retry_in(settings));
    let Some(saved) = settings.get(KEY).and_then(|rules| rules.get(scenario.id())) else {
        return rule;
    };
    if let Some(retries) = saved.get("retries").and_then(Value::as_u64) {
        rule.retries = u32::try_from(retries)
            .unwrap_or(MAX_RETRIES)
            .min(MAX_RETRIES);
    }
    if let Some(wait) = saved.get("wait").and_then(Value::as_u64) {
        rule.wait = wait.clamp(*WAIT_RANGE.start(), *WAIT_RANGE.end()) as u32;
    }
    if let Some(goes) = saved
        .get("then")
        .and_then(Value::as_str)
        .and_then(Goes::from_id)
    {
        rule.then = goes;
    }
    rule.models = saved
        .get("models")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let provider = entry.get("provider")?.as_str()?.trim();
            let id = entry.get("id")?.as_str()?.trim();
            (!provider.is_empty() && !id.is_empty()).then(|| FallbackModel {
                provider: provider.to_owned(),
                id: id.to_owned(),
            })
        })
        .take(MOST_MODELS)
        .collect();
    rule
}

/// The rules as the page shows them, in their order.
#[must_use]
pub fn rules_in(settings: &Value) -> Vec<RuleView> {
    Scenario::ALL
        .into_iter()
        .map(|scenario| {
            let rule = stored_rule(settings, scenario);
            let (label, hint) = words(scenario);
            RuleView {
                id: scenario.id().to_owned(),
                label: label.to_owned(),
                hint: hint.to_owned(),
                retries: rule.retries,
                wait: rule.wait,
                then: rule.then.id().to_owned(),
                models: rule.models,
                max_retries: MAX_RETRIES,
                min_wait: *WAIT_RANGE.start() as u32,
                max_wait: *WAIT_RANGE.end() as u32,
            }
        })
        .collect()
}

/// The rules a run follows. Models whose provider has no key are left out; "these models" with none left stops, so
/// a rule that cannot be followed does not quietly send the run somewhere the person did not choose.
#[must_use]
pub fn run_rules() -> Rules {
    rules_from(&super::stored(), |model| {
        env::provider_for(&model.provider)
            .ok()
            .filter(|_| env::is_usable(&model.provider))
    })
}

fn rules_from(
    settings: &Value,
    provider: impl Fn(&FallbackModel) -> Option<std::sync::Arc<dyn vivianne_providers::Provider>>,
) -> Rules {
    let rule = |scenario: Scenario| {
        let stored = stored_rule(settings, scenario);
        let then = match stored.then {
            Goes::Stop => Then::Stop,
            Goes::Fallbacks => Then::Fallbacks,
            Goes::Models => {
                let targets: Vec<_> = stored
                    .models
                    .iter()
                    .filter_map(|model| {
                        Some(vivianne_runtime::Target::new(provider(model)?, &model.id))
                    })
                    .collect();
                if targets.is_empty() {
                    Then::Stop
                } else {
                    Then::Models(targets)
                }
            }
        };
        Rule {
            retries: stored.retries,
            wait: Duration::from_secs(u64::from(stored.wait)),
            then,
        }
    };
    Rules::new(Scenario::ALL.map(rule))
}

fn scenario(id: &str) -> Result<Scenario, String> {
    Scenario::from_id(id).ok_or_else(|| format!("There is no rule called {id}."))
}

fn write(settings: &mut Value, scenario: Scenario, change: impl FnOnce(&mut Stored)) {
    let mut rule = stored_rule(settings, scenario);
    change(&mut rule);
    let entry = json!({
        "retries": rule.retries,
        "wait": rule.wait,
        "then": rule.then.id(),
        "models": rule.models.iter().map(|m| json!({"provider": m.provider, "id": m.id})).collect::<Vec<_>>(),
    });
    if !settings.get(KEY).is_some_and(Value::is_object) {
        settings[KEY] = json!({});
    }
    settings[KEY][scenario.id()] = entry;
}

/// Sets how many retries a kind of failure gets, how long the first waits, and where it goes after; each is held
/// inside its range.
///
/// # Errors
/// An unknown rule, a word that is not stop, fallbacks or models, or a failed write.
pub async fn set_rule(id: &str, retries: u32, wait: u32, then: &str) -> Result<(), String> {
    let scenario = scenario(id)?;
    let goes =
        Goes::from_id(then).ok_or_else(|| format!("{then} is not stop, fallbacks or models."))?;
    let retries = retries.min(MAX_RETRIES);
    let wait = u64::from(wait).clamp(*WAIT_RANGE.start(), *WAIT_RANGE.end()) as u32;
    super::save(move |settings| {
        write(settings, scenario, |rule| {
            rule.retries = retries;
            rule.wait = wait;
            rule.then = goes;
        });
    })
    .await
}

/// Adds a model, typed as `provider/model-id`, to the end of a rule's own models. One already there is not added again.
///
/// # Errors
/// An unknown rule, text that is not a model, a full list, or a failed write.
pub async fn add_rule_model(id: &str, text: &str) -> Result<(), String> {
    let scenario = scenario(id)?;
    let model = parse_fallback(text)?;
    if stored_rule(&super::stored(), scenario).models.len() >= MOST_MODELS {
        return Err(format!("A rule can name at most {MOST_MODELS} models."));
    }
    super::save(move |settings| {
        write(settings, scenario, |rule| {
            if !rule.models.contains(&model) && rule.models.len() < MOST_MODELS {
                rule.models.push(model);
            }
        });
    })
    .await
}

/// Takes the model at `index` off a rule's own models.
///
/// # Errors
/// An unknown rule, or a failed write.
pub async fn remove_rule_model(id: &str, index: usize) -> Result<(), String> {
    let scenario = scenario(id)?;
    super::save(move |settings| {
        write(settings, scenario, |rule| {
            if index < rule.models.len() {
                rule.models.remove(index);
            }
        });
    })
    .await
}

/// Puts every rule back to how the app behaved before there were rules.
///
/// # Errors
/// When it could not be written.
pub async fn reset_rules() -> Result<(), String> {
    super::save(|settings| {
        if let Some(object) = settings.as_object_mut() {
            object.remove(KEY);
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn retries(settings: &Value) -> Vec<u32> {
        rules_in(settings).iter().map(|rule| rule.retries).collect()
    }

    #[test]
    fn with_nothing_saved_the_rules_are_what_the_app_always_did() {
        let settings = json!({});
        assert_eq!(retries(&settings), [3, 3, 3, 3, 0, 0]);
        assert!(
            rules_in(&settings)
                .iter()
                .all(|rule| rule.then == "fallbacks")
        );
    }

    #[test]
    fn the_old_switch_turned_off_still_means_no_retries_until_a_rule_is_saved() {
        let mut settings = json!({"autoRetryEnabled": false});
        assert_eq!(retries(&settings), [0, 0, 0, 0, 0, 0]);
        write(&mut settings, Scenario::Timeout, |rule| rule.retries = 2);
        assert_eq!(retries(&settings), [0, 0, 2, 0, 0, 0]);
    }

    #[test]
    fn a_saved_rule_is_read_back_and_nonsense_in_the_file_is_held_in_range() {
        let settings = json!({"failureRules": {
            "overloaded": {"retries": 99, "wait": 0, "then": "elsewhere"},
            "timeout": {"retries": 1, "wait": 500, "then": "models",
                "models": [{"provider": "openai", "id": "gpt-5-nano"}, {"provider": "", "id": "x"}, 7]},
        }});
        let rules = rules_in(&settings);
        assert_eq!(
            (rules[0].retries, rules[0].wait, rules[0].then.as_str()),
            (MAX_RETRIES, 1, "fallbacks")
        );
        assert_eq!(
            (rules[2].retries, rules[2].wait, rules[2].then.as_str()),
            (1, 120, "models")
        );
        assert_eq!(
            rules[2].models,
            [FallbackModel {
                provider: "openai".into(),
                id: "gpt-5-nano".into()
            }]
        );
    }

    #[test]
    fn writing_one_rule_leaves_the_others_as_they_were() {
        let mut settings = json!({});
        write(&mut settings, Scenario::NoConnection, |rule| {
            rule.then = Goes::Stop;
            rule.wait = 9;
        });
        let rules = rules_in(&settings);
        assert_eq!(
            (rules[3].then.as_str(), rules[3].wait, rules[3].retries),
            ("stop", 9, 3)
        );
        assert_eq!(rules[0].then, "fallbacks");
    }

    #[test]
    fn models_for_a_rule_that_cannot_be_had_stop_the_run_instead_of_going_elsewhere() {
        let settings = json!({"failureRules": {"timeout": {"then": "models",
            "models": [{"provider": "nokey", "id": "m"}]}}});
        let rules = rules_from(&settings, |_| None);
        assert!(matches!(rules.rule(Scenario::Timeout).then, Then::Stop));
        assert!(matches!(
            rules.rule(Scenario::Overloaded).then,
            Then::Fallbacks
        ));
        assert_eq!(rules.rule(Scenario::Overloaded).retries, 3);
    }

    #[test]
    fn an_unknown_rule_is_refused() {
        assert!(scenario("other").is_err());
        assert!(scenario("nonsense").is_err());
    }
}
