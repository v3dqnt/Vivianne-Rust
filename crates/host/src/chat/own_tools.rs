//! What a coding agent gets from Vivianne over MCP: a short, fixed list of Vivianne's own tools (the project's
//! memory, the user's other threads in it, a language server, and every skill and plugin command on this computer), and the user's own MCP servers, so the agent has the
//! same connected tools Vivianne does.
//!
//! Not on the list, on purpose: anything that writes files or runs commands (the agent has its own, under its own
//! permission requests that Vivianne already answers), and secrets of any kind. Plan mode refuses a tool that is
//! not known to only look, as it does for Vivianne's own agent. A call outside a running turn is refused by the
//! protocol layer.

use std::path::Path;
use std::sync::Arc;

use vivianne_core::Mode;
use vivianne_providers::acp::{McpServerSpec, OfferedTool, OwnTools, ToolOutput};
use vivianne_tools::Toolbox;
use vivianne_tools::mcp::{McpServerConfig, McpTransportConfig};

/// The tools offered, with what each is for (the agent's instructions are written from this).
const OFFERED: [(&str, &str); 9] = [
    (
        "skill",
        "find and load the skills and plugin commands installed on this computer, whichever agent they were made for",
    ),
    (
        "recall",
        "search what the user said in earlier sessions: about themselves, the people in their life and this project",
    ),
    (
        "remember",
        "save a lasting fact the user tells you, or a correction of one",
    ),
    (
        "answer",
        "settle a question memory had, once the user replied to it",
    ),
    ("forget", "delete a memory the user asks you to forget"),
    (
        "list_threads",
        "list the user's other conversations in this project",
    ),
    (
        "read_thread",
        "read another of the user's conversations in this project",
    ),
    (
        "search_threads",
        "search the words of the user's other conversations in this project",
    ),
    (
        "lsp",
        "ask a language server: definitions, references, types, symbols, and the errors in a file (read-only)",
    ),
];

/// Longest answer a call may put into the agent's context.
const MAX_ANSWER_CHARS: usize = 100_000;

/// Longest name a tool may have where the agent's model sees it; one longer fails the whole request at some providers.
const LONGEST_NAME: usize = 64;

/// Vivianne's tools for one turn of an agent working in `folder`, and those of the servers in `kept` (see
/// [`carries_a_secret`]), which are called from here.
pub fn for_turn(folder: &Path, plan_mode: bool, kept: &[String]) -> OwnTools {
    let root = folder.display().to_string();
    let mut toolbox = Toolbox::coding(folder);
    vivianne_memory::agent::add_tools(&mut toolbox, &root);
    toolbox.add(vivianne_runtime::thread_tools::ListThreads::new(&root));
    toolbox.add(vivianne_runtime::thread_tools::ReadThread::new(&root));
    toolbox.add(vivianne_runtime::thread_tools::SearchThreads::new(&root));
    let mut tools: Vec<OfferedTool> = toolbox
        .definitions()
        .into_iter()
        .filter_map(|d| {
            let (_, summary) = OFFERED.iter().find(|(name, _)| *name == d.name)?;
            Some(OfferedTool {
                name: d.name,
                summary: (*summary).to_owned(),
                description: d.description,
                schema: d.parameters,
            })
        })
        .collect();
    tools.extend(kept_tools(kept, vivianne_tools::mcp::definitions()));
    let toolbox = Arc::new(toolbox);
    let offered: Vec<String> = tools.iter().map(|t| t.name.clone()).collect();
    let call = Arc::new(move |name: String, args: serde_json::Value| {
        let (toolbox, offered) = (toolbox.clone(), offered.clone());
        Box::pin(async move {
            // The protocol layer already refuses a name that is not on the list; this keeps the toolbox's other
            // tools (shell, write...) out of reach even if that ever changed.
            if !offered.contains(&name) {
                return ToolOutput::text(format!("`{name}` is not offered."), true);
            }
            if plan_mode && !Mode::Plan.allows(&name) {
                return ToolOutput::text(
                    format!("`{name}` is not available in plan mode: it would change something."),
                    true,
                );
            }
            if name.starts_with("mcp__") {
                let (said, is_error) = match vivianne_tools::mcp::call_public(&name, args).await {
                    Ok(said) => (said, false),
                    Err(why) => (why, true),
                };
                return ToolOutput::text(
                    said.chars().take(MAX_ANSWER_CHARS).collect::<String>(),
                    is_error,
                );
            }
            match toolbox.execute(&name, &args).await {
                Some(result) => ToolOutput::text(
                    result
                        .content
                        .chars()
                        .take(MAX_ANSWER_CHARS)
                        .collect::<String>(),
                    result.is_error,
                ),
                None => ToolOutput::text(format!("`{name}` is not available."), true),
            }
        }) as futures::future::BoxFuture<'static, ToolOutput>
    });
    OwnTools { tools, call }
}

/// Whether starting or reaching the server takes something secret: a variable, a header, or an address with a query or
/// a password in it. What of it is secret cannot be told apart for sure, so any counts. Such a server stays with
/// Vivianne, and the agent reaches its tools through Vivianne's own server without ever holding the key.
fn carries_a_secret(config: &McpServerConfig) -> bool {
    match &config.transport {
        McpTransportConfig::Stdio { args, env, .. } => {
            !env.is_empty() || vivianne_tools::secrets::mask(&args.join("\n")).1 > 0
        }
        McpTransportConfig::Http { url, headers } => {
            !headers.is_empty() || url.contains(['?', '@'])
        }
        McpTransportConfig::Native { .. } => false,
    }
}

fn kept_tools(kept: &[String], all: Vec<(String, String, serde_json::Value)>) -> Vec<OfferedTool> {
    let own = format!("mcp__{}__", vivianne_providers::acp::SERVER_NAME).len();
    all.into_iter()
        .filter(|(name, ..)| {
            kept.iter()
                .any(|server| name.starts_with(&format!("mcp__{server}__")))
        })
        .filter(|(name, ..)| {
            let fits = own + name.len() <= LONGEST_NAME;
            if !fits {
                eprintln!("{name} is not offered to the coding agent: its name is too long");
            }
            fits
        })
        .map(|(name, description, schema)| OfferedTool {
            name,
            // Its description says what it is for; the instructions stay short.
            summary: String::new(),
            description,
            schema,
        })
        .collect()
}

/// The user's MCP servers as an agent takes them. Left out: a server signed in through Vivianne (its token is not
/// Vivianne's to pass on), and one that carries a secret.
pub fn specs_of(configs: &[McpServerConfig]) -> Vec<McpServerSpec> {
    configs
        .iter()
        .filter(|c| !carries_a_secret(c))
        .filter_map(|c| match &c.transport {
            McpTransportConfig::Stdio { command, args, env } => Some(McpServerSpec::Stdio {
                name: c.name.clone(),
                command: command.clone(),
                args: args.clone(),
                env: env.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            }),
            McpTransportConfig::Http { url, headers } if c.auth.is_none() => {
                Some(McpServerSpec::Http {
                    name: c.name.clone(),
                    url: url.clone(),
                    headers: headers
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                })
            }
            // Signed-in and built-in connectors are Vivianne's own: their secrets are not passed on.
            McpTransportConfig::Http { .. } | McpTransportConfig::Native { .. } => None,
        })
        .collect()
}

/// The servers connected right now: those the agent is given as specs, and the names of those kept here.
pub async fn servers() -> (Vec<McpServerSpec>, Vec<String>) {
    let configs = vivianne_tools::mcp::list_servers().await;
    let kept = configs
        .iter()
        .filter(|c| carries_a_secret(c))
        .map(|c| c.name.clone())
        .collect();
    (specs_of(&configs), kept)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn only_the_fixed_list_is_offered_and_plan_mode_refuses_what_would_change_something() {
        let own = for_turn(Path::new("."), true, &[]);
        let names: Vec<&str> = own.tools.iter().map(|t| t.name.as_str()).collect();
        assert!(
            ["recall", "remember", "answer", "forget"]
                .iter()
                .all(|t| names.contains(t))
                && names.contains(&"list_threads")
                && names.contains(&"read_thread")
                && names.contains(&"lsp"),
            "{names:?}"
        );
        for never in ["shell", "write", "edit", "read", "grep", "repo_clone"] {
            assert!(
                !names.contains(&never),
                "{never} is not offered to another program"
            );
        }
        assert!(
            own.tools
                .iter()
                .all(|t| t.schema["type"] == "object" && !t.summary.is_empty())
        );
        let refused = (own.call)("shell".into(), json!({ "command": "echo hi" })).await;
        assert!(refused.is_error, "{refused:?}");
        let allowed = (own.call)("list_threads".into(), json!({})).await;
        assert!(!allowed.is_error, "{allowed:?}");
        // Another turn that is not plan mode may use what changes things; here, the same refusal for a name that is
        // not on the list at all.
        let free = for_turn(Path::new("."), false, &[]);
        assert!((free.call)("write".into(), json!({})).await.is_error);
    }

    #[test]
    fn a_server_with_a_secret_stays_here_and_only_its_tools_are_offered() {
        let server = |name: &str, transport| McpServerConfig {
            name: name.into(),
            transport,
            timeout_ms: None,
            auth: None,
            allowed_tools: None,
        };
        let http = |url: &str, headers: &[(&str, &str)]| McpTransportConfig::Http {
            url: url.into(),
            headers: headers
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        };
        let configs = [
            server(
                "keyed",
                McpTransportConfig::Stdio {
                    command: "npx".into(),
                    args: vec![],
                    env: HashMap::from([("API_KEY".to_owned(), "s3cret".to_owned())]),
                },
            ),
            server("headed", http("https://a.test/mcp", &[("X-Key", "s3cret")])),
            server("queried", http("https://a.test/mcp?key=s3cret", &[])),
        ];
        assert!(specs_of(&configs).is_empty());
        let all = ["mcp__keyed__find", "mcp__keyed2__find", "mcp__other__find"]
            .iter()
            .map(|name| {
                (
                    (*name).to_owned(),
                    "d".to_owned(),
                    json!({ "type": "object" }),
                )
            })
            .chain([(
                format!("mcp__keyed__{}", "x".repeat(60)),
                String::new(),
                json!({}),
            )])
            .collect();
        let offered = kept_tools(&["keyed".to_owned()], all);
        let names: Vec<&str> = offered.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["mcp__keyed__find"]);
    }

    #[test]
    fn the_users_servers_go_along_except_one_signed_in_through_vivianne() {
        let configs = [
            McpServerConfig {
                name: "mem".into(),
                transport: McpTransportConfig::Stdio {
                    command: "npx".into(),
                    args: vec!["-y".into(), "x".into()],
                    env: HashMap::new(),
                },
                timeout_ms: None,
                auth: None,
                allowed_tools: None,
            },
            McpServerConfig {
                name: "open".into(),
                transport: McpTransportConfig::Http {
                    url: "https://a.test/mcp".into(),
                    headers: HashMap::new(),
                },
                timeout_ms: None,
                auth: None,
                allowed_tools: None,
            },
            McpServerConfig {
                name: "signed".into(),
                transport: McpTransportConfig::Http {
                    url: "https://b.test/mcp".into(),
                    headers: HashMap::new(),
                },
                timeout_ms: None,
                auth: Some("signed".into()),
                allowed_tools: None,
            },
        ];
        let specs = specs_of(&configs);
        let names: Vec<&str> = specs
            .iter()
            .map(|s| match s {
                McpServerSpec::Stdio { name, .. } | McpServerSpec::Http { name, .. } => {
                    name.as_str()
                }
            })
            .collect();
        assert_eq!(names, ["mem", "open"]);
    }
}
