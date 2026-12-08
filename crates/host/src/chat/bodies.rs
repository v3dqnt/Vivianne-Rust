//! What is shown under a tool call's row, one shape per tool. A tool whose words are not in the shape it normally
//! writes is shown as they came.

use serde::Serialize;

use super::items::ToolItem;
use super::toolcalls::{self, Problems};

#[derive(Debug, PartialEq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Body {
    /// The output as it came. The interface already has it, so it is not sent twice.
    Plain,
    /// The same, from a call that failed.
    Failed,
    Read(toolcalls::ReadView),
    Ls(toolcalls::LsView),
    Grep(toolcalls::GrepView),
    Glob(toolcalls::GlobView),
    Search(toolcalls::SearchView),
    /// Label and value rows, then any lines printed as they are.
    Facts {
        facts: Vec<(String, String)>,
        structure: Vec<String>,
    },
    /// A memory the agent wrote, with the id it can be taken back by.
    Remembered {
        id: String,
        text: String,
    },
    /// What the advisor or the council said: the call, what was asked, and each point with who made it.
    Review(ReviewView),
    Clean(String),
    Unchecked(String),
    Problems(Vec<Problem>),
    /// An edit as the lines it removed and the lines it added.
    Diff {
        removed: Vec<String>,
        added: Vec<String>,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct ReviewView {
    pub council: bool,
    /// `approve`, `revise`, `reject`, `need_facts` or `no_progress`.
    pub verdict: String,
    pub question: String,
    /// How many facts the agent brought.
    pub facts: usize,
    /// Each point, and who made it when it was a council member.
    pub points: Vec<(Option<String>, String)>,
    pub needs: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub text: String,
    pub error: bool,
}

/// `None` while the call is still running.
#[must_use]
pub fn body_of(tool: &ToolItem) -> Option<Body> {
    let output = tool.output.as_deref()?;
    if tool.is_error {
        return Some(Body::Failed);
    }
    let body = match tool.name.as_str() {
        "read" => toolcalls::read(output).map(Body::Read),
        "ls" => Some(Body::Ls(toolcalls::ls(output))),
        "grep" => toolcalls::grep(output).map(Body::Grep),
        "glob" => toolcalls::glob(output).map(Body::Glob),
        "code_search" => toolcalls::code_search(output).map(Body::Search),
        "repo_clone" => Some(clone_facts(output)),
        "repo_overview" => Some(overview(tool, output)),
        "diagnostics" => Some(match toolcalls::diagnostics(output) {
            Problems::Clean(text) => Body::Clean(text),
            Problems::Unchecked(text) => Body::Unchecked(text),
            Problems::Found(lines) => Body::Problems(
                lines
                    .into_iter()
                    .map(|text| Problem {
                        error: text.contains("ERROR") || text.starts_with("error"),
                        text,
                    })
                    .collect(),
            ),
        }),
        "remember" => remembered(tool),
        "consult_advisor" | "present_plan" | "council_review" => review(tool).map(Body::Review),
        "edit" => {
            let side = |key: &str| {
                tool.args[key]
                    .as_str()
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect()
            };
            Some(Body::Diff {
                removed: side("old_string"),
                added: side("new_string"),
            })
        }
        _ => None,
    };
    Some(body.unwrap_or(Body::Plain))
}

/// A point written `[name] text` by the council, split into who and what. Anything else has no one to name.
fn point(text: &str) -> (Option<String>, String) {
    text.strip_prefix('[')
        .and_then(|rest| rest.split_once("] "))
        .map_or((None, text.to_owned()), |(who, said)| {
            (Some(who.to_owned()), said.to_owned())
        })
}

/// What the advisor's or the council's tool reported, from the details it sent along with its words.
fn review(tool: &ToolItem) -> Option<ReviewView> {
    let details = tool.details.as_ref()?;
    let (council, row) = match details.get("council") {
        Some(row) => (true, row),
        None => (false, details.get("advisor")?),
    };
    let strings = |key: &str| -> Vec<String> {
        row[key]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(ReviewView {
        council,
        verdict: row["verdict"].as_str()?.to_owned(),
        question: row["question"].as_str().unwrap_or_default().to_owned(),
        facts: row["facts"].as_array().map_or(0, Vec::len),
        points: strings("points").iter().map(|p| point(p)).collect(),
        needs: strings("needs"),
    })
}

/// The memory a `remember` call wrote: only when the call reported its id, which a refusal does not.
fn remembered(tool: &ToolItem) -> Option<Body> {
    let memory = tool.details.as_ref()?.get("memory")?;
    Some(Body::Remembered {
        id: memory["id"].as_str()?.to_owned(),
        text: memory["text"].as_str().unwrap_or_default().to_owned(),
    })
}

fn clone_facts(output: &str) -> Body {
    let mut facts = toolcalls::key_values(output);
    facts.retain(|(key, _)| !key.starts_with("Repository"));
    Body::Facts {
        facts,
        structure: Vec::new(),
    }
}

/// What `repo_overview` found, then the structure it printed.
fn overview(tool: &ToolItem, output: &str) -> Body {
    let details = tool.details.as_ref();
    let mut facts = Vec::new();
    if let Some(manager) = details
        .and_then(|d| d["packageManager"].as_str())
        .filter(|s| !s.is_empty())
    {
        facts.push(("Package manager".to_owned(), manager.to_owned()));
    }
    for (label, key) in [
        ("Ecosystems", "ecosystems"),
        ("Dependencies", "dependencyFiles"),
        ("Entrypoints", "entrypoints"),
    ] {
        let values: Vec<&str> = details
            .and_then(|d| d[key].as_array())
            .map(|list| list.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        if !values.is_empty() {
            facts.push((label.to_owned(), values.join(", ")));
        }
    }
    let structure = output
        .lines()
        .skip_while(|l| !l.starts_with("Top-level structure"))
        .skip(1)
        .map(str::to_owned)
        .collect();
    Body::Facts { facts, structure }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn tool(name: &str, details: Option<Value>) -> ToolItem {
        ToolItem {
            id: "t".into(),
            name: name.into(),
            args: json!({}),
            output: Some("text".into()),
            is_error: false,
            details,
        }
    }

    #[test]
    fn a_council_review_names_who_made_each_point() {
        let item = tool(
            "council_review",
            Some(
                json!({"council": {"question": "ship it?", "facts": ["a", "b"], "verdict": "revise",
                "points": ["[claude-acp] no index", "plain point"], "needs": ["the schema"]}}),
            ),
        );
        let Some(Body::Review(view)) = body_of(&item) else {
            panic!("a review")
        };
        assert!(view.council && view.verdict == "revise" && view.facts == 2);
        assert_eq!(
            view.points,
            [
                (Some("claude-acp".to_owned()), "no index".to_owned()),
                (None, "plain point".to_owned())
            ]
        );
        assert_eq!(view.needs, ["the schema"]);
    }

    #[test]
    fn an_advisor_without_details_is_shown_as_it_came() {
        assert_eq!(body_of(&tool("consult_advisor", None)), Some(Body::Plain));
        let advisor = tool(
            "present_plan",
            Some(json!({"advisor": {"verdict": "approve"}})),
        );
        assert!(matches!(body_of(&advisor), Some(Body::Review(v)) if !v.council));
    }
}
