//! Who sits on an LLM council (docs/plans/council.md): three or more different agents that each review the same work
//! on their own. A member is a model reached through an API key, or a coding agent reached over the Agent Client
//! Protocol. Pure: the settings value in, a checked list of members or one sentence saying what is wrong out.
//!
//! This is not the advisor (`advisors.rs`). The advisor is one bigger model a smaller one consults while it works;
//! a council is a panel that is shown finished work and judges it.

use serde_json::Value;

/// Fewest members a council has.
pub const MIN_MEMBERS: usize = 3;
/// Most members, because each one costs a full review.
pub const MAX_MEMBERS: usize = 7;

/// One seat on the council.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    /// A model on a provider the person has a key for.
    Api { provider: String, model: String },
    /// A coding agent from the Agent Client Protocol registry, such as `claude-acp` or `codex-acp`.
    Acp { agent: String },
}

impl Member {
    /// The name shown beside this member's points.
    #[must_use]
    pub fn name(&self) -> String {
        match self {
            Self::Api { provider, model } => format!("{provider} {model}"),
            Self::Acp { agent } => agent.clone(),
        }
    }
}

fn text(entry: &Value, field: &str) -> Option<String> {
    entry
        .get(field)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 200 && !s.contains(char::is_control))
        .map(str::to_owned)
}

/// Reads `councilMembers`: a list of `{"kind": "api", "provider", "id"}` and `{"kind": "acp", "agent"}`. Absent is
/// `Ok(None)` (no council); present but wrong is `Err` saying why, so a typo is never a council of fewer seats.
pub fn parse(settings: &Value) -> Result<Option<Vec<Member>>, String> {
    let Some(list) = settings.get("councilMembers") else {
        return Ok(None);
    };
    let list = list.as_array().ok_or("councilMembers must be a list")?;
    let mut members: Vec<Member> = Vec::new();
    for (i, entry) in list.iter().enumerate() {
        let seat = i + 1;
        let member = match entry.get("kind").and_then(Value::as_str) {
            Some("api") => Member::Api {
                provider: text(entry, "provider")
                    .ok_or_else(|| format!("member {seat}: an api member needs a provider"))?,
                model: text(entry, "id")
                    .ok_or_else(|| format!("member {seat}: an api member needs an id"))?,
            },
            Some("acp") => Member::Acp {
                agent: text(entry, "agent")
                    .ok_or_else(|| format!("member {seat}: an acp member needs an agent"))?,
            },
            _ => return Err(format!("member {seat}: kind must be api or acp")),
        };
        if members.contains(&member) {
            return Err(format!("{} is on the council twice", member.name()));
        }
        members.push(member);
    }
    if members.len() < MIN_MEMBERS {
        return Err(format!(
            "a council needs at least {MIN_MEMBERS} members; {} given",
            members.len()
        ));
    }
    if members.len() > MAX_MEMBERS {
        return Err(format!(
            "a council has at most {MAX_MEMBERS} members; {} given",
            members.len()
        ));
    }
    Ok(Some(members))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn api(p: &str, m: &str) -> Value {
        json!({"kind": "api", "provider": p, "id": m})
    }

    #[test]
    fn no_setting_is_no_council() {
        assert_eq!(parse(&json!({})), Ok(None));
    }

    #[test]
    fn api_and_acp_members_mix_in_one_council() {
        let s = json!({"councilMembers": [
            api("anthropic", "a"), api("openai", "b"), {"kind": "acp", "agent": "codex-acp"}]});
        let members = parse(&s).unwrap().unwrap();
        assert_eq!(members.len(), 3);
        assert_eq!(members[2].name(), "codex-acp");
        assert_eq!(members[0].name(), "anthropic a");
    }

    #[test]
    fn every_way_to_get_it_wrong_says_so_and_is_never_a_smaller_council() {
        let bad = |list: Value| parse(&json!({ "councilMembers": list })).unwrap_err();
        assert!(bad(json!([api("a", "b"), api("c", "d")])).contains("at least 3"));
        assert!(bad(json!("x")).contains("must be a list"));
        assert!(bad(json!([api("a", "b"), api("c", "d"), {"kind": "cli"}])).contains("api or acp"));
        assert!(
            bad(json!([api("a", "b"), api("c", "d"), {"kind": "acp"}])).contains("needs an agent")
        );
        assert!(
            bad(json!([api("a", "b"), api("c", "d"), {"kind": "api", "provider": "p"}]))
                .contains("needs an id")
        );
        assert!(bad(json!([api("a", "b"), api("c", "d"), api("a", "b")])).contains("twice"));
        let eight: Vec<Value> = (0..8).map(|i| api("p", &i.to_string())).collect();
        assert!(bad(json!(eight)).contains("at most 7"));
    }

    #[test]
    fn two_models_of_one_provider_are_two_members() {
        let s = json!({"councilMembers": [api("anthropic", "a"), api("anthropic", "b"), api("openai", "c")]});
        assert_eq!(parse(&s).unwrap().unwrap().len(), 3);
    }
}
