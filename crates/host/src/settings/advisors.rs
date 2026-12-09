//! The advisor and the council (docs/plans/advisor.md): one bigger model the agent may consult, or a panel that
//! reviews finished work. Both are kept in `settings.json` (`advisorModel`, `councilMembers`) and never in a
//! repository's `.viv.json`. A council that breaks a rule is no council, so the page says what is missing.

use serde::Serialize;
use serde_json::{Value, json};
use vivianne_core::advisors::{self, ADVISORS};
use vivianne_core::council::{self, MAX_MEMBERS, MIN_MEMBERS, Member};
use vivianne_providers::env;

use super::{save, stored};
use crate::settings::providers::agents;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    /// `provider/model-id`.
    pub value: String,
    pub label: String,
    /// The provider has a key, so this can be picked.
    pub keyed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seat {
    /// `api` or `acp`.
    pub kind: String,
    /// `provider/model-id` for an api member, the agent's id for a coding agent.
    pub value: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Agent {
    pub id: String,
    pub name: String,
    pub ready: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    /// The advisor in use, as `provider/model-id`.
    pub advisor: Option<String>,
    pub advisors: Vec<Choice>,
    pub members: Vec<Seat>,
    /// Why the council as written is not in use, when it is not.
    pub problem: Option<String>,
    pub agents: Vec<Agent>,
    pub min: usize,
    pub max: usize,
}

fn token(provider: &str, id: &str) -> String {
    format!("{provider}/{id}")
}

fn seat(member: &Member) -> Seat {
    match member {
        Member::Api { provider, model } => Seat {
            kind: "api".into(),
            value: token(provider, model),
            name: member.name(),
        },
        Member::Acp { agent } => Seat {
            kind: "acp".into(),
            value: agent.clone(),
            name: agent.clone(),
        },
    }
}

fn json_of(member: &Member) -> Value {
    match member {
        Member::Api { provider, model } => {
            json!({"kind": "api", "provider": provider, "id": model})
        }
        Member::Acp { agent } => json!({"kind": "acp", "agent": agent}),
    }
}

/// The seats as written, whether or not they make a council yet.
fn written(settings: &Value) -> Vec<Member> {
    settings
        .get("councilMembers")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|entry| {
                    let text = |k: &str| entry.get(k).and_then(Value::as_str).map(str::to_owned);
                    match entry.get("kind").and_then(Value::as_str) {
                        Some("api") => Some(Member::Api {
                            provider: text("provider")?,
                            model: text("id")?,
                        }),
                        Some("acp") => Some(Member::Acp {
                            agent: text("agent")?,
                        }),
                        _ => None,
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

#[must_use]
pub fn view(settings: &Value, found: &[Agent]) -> Page {
    let members = written(settings);
    let problem = if members.is_empty() {
        None
    } else {
        env::council_in(settings).err()
    };
    Page {
        advisor: env::advisor_in(settings).map(|s| token(&s.provider, &s.model)),
        advisors: ADVISORS
            .iter()
            .map(|a| Choice {
                value: token(a.provider, a.model),
                label: a.label.to_owned(),
                keyed: env::is_usable(a.provider),
            })
            .collect(),
        members: members.iter().map(seat).collect(),
        problem,
        agents: found.to_vec(),
        min: MIN_MEMBERS,
        max: MAX_MEMBERS,
    }
}

pub async fn read() -> Page {
    let found = agents::list()
        .await
        .into_iter()
        .map(|a| Agent {
            id: a.id,
            name: a.name,
            ready: a.ready,
        })
        .collect::<Vec<_>>();
    view(&vivianne_ai::host::read_settings_json().await, &found)
}

fn split(value: &str) -> Option<(&str, &str)> {
    let (provider, id) = value.split_once('/')?;
    (!provider.is_empty() && !id.is_empty()).then_some((provider, id))
}

/// Picks the advisor, or clears it. Only an entry of the fixed table, with a key, can be picked.
///
/// # Errors
/// A model that is not on the list, one without a key, or a failed write.
pub async fn set_advisor(value: Option<&str>) -> Result<(), String> {
    let chosen = match value.filter(|v| !v.is_empty()) {
        None => None,
        Some(value) => {
            let (provider, id) = split(value).ok_or("Write the advisor as provider/model-id.")?;
            let entry = advisors::find(provider, id)
                .ok_or_else(|| format!("{value} is not a model that may advise."))?;
            if !env::is_usable(provider) {
                return Err(format!(
                    "{provider} has no key. Add one in Providers first."
                ));
            }
            Some(entry)
        }
    };
    save(move |settings| {
        let Some(map) = settings.as_object_mut() else {
            return;
        };
        match chosen {
            Some(a) => {
                map.insert(
                    "advisorModel".into(),
                    json!({"provider": a.provider, "id": a.model}),
                );
            }
            None => {
                map.remove("advisorModel");
            }
        }
    })
    .await
}

fn member_from(kind: &str, value: &str) -> Result<Member, String> {
    match kind {
        "api" => {
            let (provider, id) = split(value).ok_or("Write the model as provider/model-id.")?;
            if !env::is_usable(provider) {
                return Err(format!(
                    "{provider} has no key. Add one in Providers first."
                ));
            }
            Ok(Member::Api {
                provider: provider.to_owned(),
                model: id.to_owned(),
            })
        }
        "acp" if !value.trim().is_empty() => Ok(Member::Acp {
            agent: value.trim().to_owned(),
        }),
        "acp" => Err("Pick a coding agent.".to_owned()),
        other => Err(format!("A council seat is api or acp, not {other}.")),
    }
}

fn store(settings: &mut Value, members: &[Member]) {
    let Some(map) = settings.as_object_mut() else {
        return;
    };
    if members.is_empty() {
        map.remove("councilMembers");
    } else {
        map.insert(
            "councilMembers".into(),
            Value::Array(members.iter().map(json_of).collect()),
        );
    }
}

/// Seats one more member. A council needs at least three before it is used; until then the page says so.
///
/// # Errors
/// A repeat, a full council, a model with no key, or a failed write.
pub async fn add_member(kind: &str, value: &str) -> Result<(), String> {
    let member = member_from(kind, value)?;
    let members = written(&stored());
    if members.contains(&member) {
        return Err(format!("{} is on the council already.", member.name()));
    }
    if members.len() >= MAX_MEMBERS {
        return Err(format!("A council has at most {MAX_MEMBERS} members."));
    }
    // The checks above are for the message; the change is made on the settings as they are under the save's lock,
    // so a member added or removed in between is not lost.
    save(move |settings| {
        let mut members = written(settings);
        if !members.contains(&member) && members.len() < MAX_MEMBERS {
            members.push(member);
            store(settings, &members);
        }
    })
    .await
}

/// Takes one member off. Removing the last one removes the council.
///
/// # Errors
/// A seat that is not there, or a failed write.
pub async fn remove_member(kind: &str, value: &str) -> Result<(), String> {
    let member = member_from(kind, value).or_else(|_| match (kind, split(value)) {
        // A member whose provider lost its key can still be taken off.
        ("api", Some((provider, id))) => Ok(Member::Api {
            provider: provider.to_owned(),
            model: id.to_owned(),
        }),
        (_, _) => Err("That is not a seat on the council.".to_owned()),
    })?;
    let mut members = written(&stored());
    let before = members.len();
    members.retain(|m| *m != member);
    if members.len() == before {
        return Err("That is not a seat on the council.".to_owned());
    }
    save(move |settings| {
        let mut members = written(settings);
        members.retain(|m| *m != member);
        store(settings, &members);
    })
    .await
}

// The same rules the loop applies when it reads the setting.
#[allow(dead_code)]
fn is_a_council(settings: &Value) -> bool {
    matches!(council::parse(settings), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str) -> Value {
        json!({"kind": "acp", "agent": id})
    }

    #[test]
    fn no_setting_is_no_advisor_and_no_council() {
        let page = view(&json!({}), &[]);
        assert!(page.advisor.is_none() && page.members.is_empty() && page.problem.is_none());
        assert_eq!(page.advisors.len(), ADVISORS.len());
    }

    #[test]
    fn two_seats_are_shown_with_what_is_missing() {
        let settings = json!({"councilMembers": [agent("a"), agent("b")]});
        let page = view(&settings, &[]);
        assert_eq!(page.members.len(), 2);
        assert!(
            page.problem
                .as_deref()
                .is_some_and(|p| p.contains("at least 3"))
        );
    }

    #[test]
    fn three_distinct_coding_agents_are_a_council() {
        let settings = json!({"councilMembers": [agent("a"), agent("b"), agent("c")]});
        let page = view(&settings, &[]);
        assert!(page.problem.is_none() && is_a_council(&settings));
    }

    #[test]
    fn a_seat_is_written_and_read_back() {
        let mut settings = json!({});
        let members = vec![
            Member::Api {
                provider: "openai".into(),
                model: "gpt-5.5-pro".into(),
            },
            Member::Acp {
                agent: "codex-acp".into(),
            },
        ];
        store(&mut settings, &members);
        assert_eq!(written(&settings), members);
        store(&mut settings, &[]);
        assert!(settings.get("councilMembers").is_none());
    }

    #[test]
    fn a_model_is_written_provider_slash_id() {
        assert_eq!(split("openai/gpt-5.5-pro"), Some(("openai", "gpt-5.5-pro")));
        assert_eq!(split("openai"), None);
        assert!(member_from("acp", " ").is_err());
        assert!(member_from("ssh", "x").is_err());
    }
}
