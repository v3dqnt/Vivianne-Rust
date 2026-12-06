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
