//! What a tool call's row says: what ran, on what, and how it went. A tool's own words are never put here.

use serde::Serialize;

use super::items::ToolItem;
use super::toolcalls;
use crate::text::{bytes, plural};

/// The kind of picture a row leads with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Symbol {
    Bot,
    Dashboard,
    File,
    FileText,
    FolderOpen,
    Github,
    Network,
    Replace,
    Search,
    Terminal,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Plain,
    Good,
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Header {
    pub symbol: Symbol,
    pub verb: &'static str,
    /// What it ran on: a path, a pattern, a command.
    pub target: String,
    pub chip: Option<(String, Tone)>,
}

fn arg<'a>(tool: &'a ToolItem, key: &str) -> Option<&'a str> {
    tool.args[key].as_str().filter(|s| !s.is_empty())
}

fn detail_u64(tool: &ToolItem, key: &str) -> Option<u64> {
    tool.details.as_ref()?[key].as_u64()
}

fn detail_str<'a>(tool: &'a ToolItem, key: &str) -> Option<&'a str> {
    tool.details.as_ref()?[key]
        .as_str()
        .filter(|s| !s.is_empty())
}

/// The desktop tools in the words a person would use: "Clicked @s1:e5", "Looked at Notepad". What a tool returned is
/// never shown here (it is private, and the transcript folds it); only whether it worked.
fn desktop_header(tool: &ToolItem) -> Header {
    let name = tool
        .name
        .strip_prefix(vivianne_core::COMPUTER_PREFIX)
        .unwrap_or(&tool.name);
    let app = arg(tool, "app")
        .or_else(|| arg(tool, "title"))
        .map(str::to_owned);
    let target_ref = arg(tool, "ref_id").map(str::to_owned);
    let (verb, target) = match name {
        "snapshot" => ("Looked at", app.unwrap_or_else(|| "the desktop".to_owned())),
        "find" => ("Searched", app.unwrap_or_else(|| "an app".to_owned())),
        "get" | "is" => ("Read", target_ref.unwrap_or_default()),
        "screenshot" => (
            "Screenshot of",
            app.unwrap_or_else(|| "the screen".to_owned()),
        ),
        "click" => ("Clicked", target_ref.unwrap_or_default()),
        "right_click" => ("Right-clicked", target_ref.unwrap_or_default()),
        "type" => ("Typed into", target_ref.unwrap_or_default()),
        "set_value" | "clear" => ("Changed", target_ref.unwrap_or_default()),
        "press" => ("Pressed", arg(tool, "combo").unwrap_or_default().to_owned()),
        "launch" => ("Opened", app.unwrap_or_default()),
        "close_app" => ("Closed", app.unwrap_or_default()),
        "list_windows" | "list_apps" => ("Listed", "windows and apps".to_owned()),
        "focus_window" => ("Focused", app.unwrap_or_default()),
        "wait" => ("Waited", app.unwrap_or_default()),
        other => ("Desktop", other.replace('_', " ")),
    };
    let ok = tool
        .output
        .as_deref()
        .and_then(|o| serde_json::from_str::<serde_json::Value>(o).ok())
        .map(|j| j["ok"] == true);
    Header {
        symbol: Symbol::Bot,
        verb,
        target,
        chip: ok
            .map(|good| {
                if good {
                    ("Worked".to_owned(), Tone::Good)
                } else {
                    ("Didn't work".to_owned(), Tone::Bad)
                }
            })
            .or(Some(("Desktop".to_owned(), Tone::Plain))),
    }
}

/// The site of a web address, for a row that says where the agent went: `https://a.test/x?y` is `a.test`.
fn site(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split(['/', '?', '#'])
        .next()
        .unwrap_or(rest)
        .to_owned()
}

/// The browser tools in the words a person would use: "Opened a.test", "Clicked @e3". The page's own words are never
/// shown here; only where the agent went and what it did to the page.
fn browser_header(tool: &ToolItem) -> Header {
    let name = tool
        .name
        .strip_prefix(vivianne_core::BROWSER_PREFIX)
        .unwrap_or(&tool.name);
    let selector = arg(tool, "selector").unwrap_or_default().to_owned();
    let (verb, target) = match name {
        "open" => ("Opened", site(arg(tool, "url").unwrap_or_default())),
        "read" => ("Read", site(arg(tool, "url").unwrap_or_default())),
        "snapshot" => ("Looked at", "the page".to_owned()),
        "click" => ("Clicked", selector),
        "fill" | "type" => ("Typed into", selector),
        "press" => ("Pressed", arg(tool, "key").unwrap_or_default().to_owned()),
        "select" | "check" | "uncheck" => ("Changed", selector),
        "scroll" => ("Scrolled", "the page".to_owned()),
        "back" | "forward" | "reload" => ("Went", name.to_owned()),
        "find" => ("Searched", arg(tool, "text").unwrap_or_default().to_owned()),
        "close" => ("Closed", "the browser".to_owned()),
        other => ("Browser", other.replace('_', " ")),
    };
    Header {
        symbol: Symbol::Bot,
        verb,
        target,
        chip: Some(("Browser".to_owned(), Tone::Plain)),
    }
}

/// The advisor and the council, which are different things and read differently: the smaller model "consults the
/// advisor" (one bigger model, mid-task), and the "council reviews" (several reviewers, finished work). While the
/// call runs the row says so, so the person sees who the agent is waiting on; after, the chip is what they decided.
fn review_header(tool: &ToolItem) -> Header {
    let running = tool.output.is_none();
    let (verb, target) = match (tool.name.as_str(), running) {
        ("council_review", true) => ("Council reviewing", "the work"),
        ("council_review", false) => ("Council reviewed", "the work"),
        ("present_plan", true) => ("Advisor reviewing", "the plan"),
        ("present_plan", false) => ("Advisor reviewed", "the plan"),
        (_, true) => ("Consulting the advisor", ""),
        (_, false) => ("Consulted the advisor", ""),
    };
    let key = if tool.name == "council_review" {
        "council"
    } else {
        "advisor"
    };
    let verdict = tool
        .details
        .as_ref()
        .and_then(|d| d[key]["verdict"].as_str());
    let chip = verdict.map(|v| {
        let (text, tone) = match v {
            "approve" => ("Approved", Tone::Good),
            "revise" | "open" => ("Changes suggested", Tone::Bad),
            "need_facts" => ("Wants more facts", Tone::Plain),
            "no_progress" => ("Closed, still open", Tone::Plain),
            "not_reviewed" => ("Not reviewed", Tone::Bad),
            _ => ("Answered", Tone::Plain),
        };
        (text.to_owned(), tone)
    });
    Header {
        symbol: Symbol::Bot,
        verb,
        target: target.to_owned(),
        chip,
    }
}

/// A flat match: one arm per tool, so it stays one long function.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn header_of(tool: &ToolItem) -> Header {
    let path = arg(tool, "path").unwrap_or(".").to_owned();
    let plain = |chip: Option<String>| chip.map(|c| (c, Tone::Plain));
    let mut header = match tool.name.as_str() {
        "read" => {
            let (lines, shown) = (detail_u64(tool, "lines"), detail_u64(tool, "shown"));
            let chip = match (lines, shown) {
                (Some(l), Some(s)) if s < l => Some(format!("{s} of {l} lines")),
                (Some(l), _) => Some(plural(l, "line", "lines")),
                _ => None,
            };
            Header {
                symbol: Symbol::FileText,
                verb: "Read",
                target: path,
                chip: plain(chip),
            }
        }
        "ls" => Header {
            symbol: Symbol::FolderOpen,
            verb: "Listed",
            target: path,
            chip: plain(detail_u64(tool, "entries").map(|n| plural(n, "entry", "entries"))),
        },
        "grep" => {
            let partial = tool
                .details
                .as_ref()
                .is_some_and(|d| d["scan_capped"] == true);
            let chip = detail_u64(tool, "matches").map(|n| {
                format!(
                    "{}{}",
                    plural(n, "match", "matches"),
                    if partial { ", partial" } else { "" }
                )
            });
            let pattern = arg(tool, "pattern").unwrap_or_default();
            Header {
                symbol: Symbol::Search,
                verb: "Searched",
                target: format!("/{pattern}/"),
                chip: plain(chip),
            }
        }
        "glob" => {
            let count = tool
                .output
                .as_deref()
                .and_then(toolcalls::glob)
                .map(|g| g.paths.len() as u64);
            Header {
                symbol: Symbol::Search,
                verb: "Found files",
                target: arg(tool, "pattern").unwrap_or_default().to_owned(),
                chip: plain(count.map(|n| plural(n, "file", "files"))),
            }
        }
        "code_search" => {
            let mode = if tool.details.as_ref().is_some_and(|d| d["semantic"] == true) {
                "semantic"
            } else {
                "keyword"
            };
            Header {
                symbol: Symbol::Search,
                verb: "Searched code",
                target: arg(tool, "query").unwrap_or_default().to_owned(),
                chip: plain(
                    detail_u64(tool, "results")
                        .map(|n| format!("{}, {mode}", plural(n, "result", "results"))),
                ),
            }
        }
        "repo_clone" => Header {
            symbol: Symbol::Github,
            verb: "Repository",
            target: detail_str(tool, "repository")
                .or(arg(tool, "repository"))
                .unwrap_or_default()
                .to_owned(),
            chip: plain(detail_str(tool, "status").map(str::to_owned)),
        },
        "repo_overview" => Header {
            symbol: Symbol::Dashboard,
            verb: "Overview",
            target: detail_str(tool, "repository").map_or(path, str::to_owned),
            chip: plain(detail_str(tool, "packageManager").map(str::to_owned)),
        },
        "diagnostics" => {
            let chip = tool
                .output
                .as_deref()
                .map(|o| match toolcalls::diagnostics(o) {
                    toolcalls::Problems::Clean(_) => ("No problems".to_owned(), Tone::Good),
                    toolcalls::Problems::Unchecked(_) => ("Not checked".to_owned(), Tone::Plain),
                    toolcalls::Problems::Found(lines) => {
                        (plural(lines.len() as u64, "line", "lines"), Tone::Bad)
                    }
                });
            Header {
                symbol: Symbol::Warning,
                verb: "Checked",
                target: path,
                chip,
            }
        }
        "lsp" => {
            let operation = arg(tool, "operation").unwrap_or("query");
            let at = arg(tool, "path").map(|p| {
                format!(
                    " {p}{}",
                    tool.args["line"]
                        .as_u64()
                        .map_or(String::new(), |l| format!(":{l}"))
                )
            });
            Header {
                symbol: Symbol::Network,
                verb: "Language server",
                target: format!("{operation}{}", at.unwrap_or_default()),
                chip: None,
            }
        }
        // A coding agent connected over ACP has its commands called "bash".
        "shell" | "bash" => {
            let code = tool.details.as_ref().and_then(|d| d["exit_code"].as_i64());
            let chip = code.map(|c| {
                (
                    format!("exit {c}"),
                    if c == 0 { Tone::Good } else { Tone::Bad },
                )
            });
            Header {
                symbol: Symbol::Terminal,
                verb: "Ran",
                target: arg(tool, "command").unwrap_or_default().to_owned(),
                chip,
            }
        }
        "write" => Header {
            symbol: Symbol::File,
            verb: "Wrote",
            target: path,
            chip: plain(detail_u64(tool, "bytes").map(bytes)),
        },
        "edit" => Header {
            symbol: Symbol::Replace,
            verb: "Edited",
            target: path,
            chip: None,
        },
        "remember" => Header {
            symbol: Symbol::Search,
            verb: "Remembered",
            target: "for later".to_owned(),
            chip: None,
        },
        "memory_recall" => Header {
            symbol: Symbol::Search,
            verb: "Recalled",
            target: "from memory".to_owned(),
            chip: None,
        },
        "consult_advisor" | "present_plan" | "council_review" => review_header(tool),
        other if other.starts_with(vivianne_core::COMPUTER_PREFIX) => desktop_header(tool),
        other if other.starts_with(vivianne_core::BROWSER_PREFIX) => browser_header(tool),
        other => Header {
            symbol: Symbol::Bot,
            verb: "Used",
            target: other.to_owned(),
            chip: None,
        },
    };
    if tool.is_error {
        header.chip = Some(("Failed".to_owned(), Tone::Bad));
    }
    header
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn tool(name: &str, args: Value, output: Option<&str>, details: Option<Value>) -> ToolItem {
        ToolItem {
            id: "1".into(),
            name: name.into(),
            args,
            output: output.map(str::to_owned),
            is_error: false,
            details,
        }
    }

    #[test]
    fn the_advisor_and_the_council_say_who_is_being_waited_on_and_what_they_decided() {
        let running = |name| header_of(&tool(name, json!({}), None, None));
        assert_eq!(running("consult_advisor").verb, "Consulting the advisor");
        assert_eq!(running("council_review").verb, "Council reviewing");
        assert_eq!(running("present_plan").verb, "Advisor reviewing");
        assert!(running("council_review").chip.is_none());

        let done = header_of(&tool(
            "council_review",
            json!({}),
            Some("Council verdict: approve."),
            Some(json!({"council": {"verdict": "approve"}})),
        ));
        assert_eq!(done.verb, "Council reviewed");
        assert_eq!(done.chip, Some(("Approved".to_owned(), Tone::Good)));

        let revised = header_of(&tool(
            "consult_advisor",
            json!({}),
            Some("Advisor verdict: revise."),
            Some(json!({"advisor": {"verdict": "revise"}})),
        ));
        assert_eq!(revised.verb, "Consulted the advisor");
        assert_eq!(
            revised.chip,
            Some(("Changes suggested".to_owned(), Tone::Bad))
        );
    }

    #[test]
    fn a_command_says_what_ran_and_how_it_ended() {
        let ran = header_of(&tool(
            "shell",
            json!({"command": "cargo test"}),
            Some("ok"),
            Some(json!({"exit_code": 1})),
        ));
        assert_eq!((ran.verb, ran.target.as_str()), ("Ran", "cargo test"));
        assert_eq!(ran.chip, Some(("exit 1".to_owned(), Tone::Bad)));
    }

    #[test]
    fn a_read_counts_its_lines_and_a_failure_replaces_the_count() {
        let mut item = tool(
            "read",
            json!({"path": "a.rs"}),
            Some(""),
            Some(json!({"lines": 40, "shown": 10})),
        );
        assert_eq!(
            header_of(&item).chip,
            Some(("10 of 40 lines".to_owned(), Tone::Plain))
        );
        item.is_error = true;
        assert_eq!(
            header_of(&item).chip,
            Some(("Failed".to_owned(), Tone::Bad))
        );
    }

    #[test]
    fn a_page_is_named_by_its_site_only() {
        let name = format!("{}open", vivianne_core::BROWSER_PREFIX);
        let opened = header_of(&tool(
            &name,
            json!({"url": "https://a.test/x?token=1"}),
            None,
            None,
        ));
        assert_eq!((opened.verb, opened.target.as_str()), ("Opened", "a.test"));
    }

    #[test]
    fn a_row_travels_with_its_call_to_an_interface() {
        let sent = serde_json::to_value(tool("ls", json!({"path": "src"}), None, None)).unwrap();
        assert_eq!(sent["header"]["verb"], "Listed");
        assert_eq!(sent["header"]["target"], "src");
        assert_eq!(sent["header"]["symbol"], "folder_open");
    }
}
