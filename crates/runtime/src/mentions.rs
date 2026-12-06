//! What the composer offers while `@` or `/` is being typed, and what a pick puts back. Files come from the project
//! walk, conversations from the saved threads, commands are the composer's own settings.
//!
//! Port of the parts of `ui-input-trigger`, `ui-reference` and `ui-commands` that have a backend here.

use std::path::Path;
use std::sync::Arc;

use vivianne_context::file_ref::{self, Kind, WorkspaceSearch};
use vivianne_core::{Mode, Thinking};
use vivianne_providers::acp::AgentCommand;
use vivianne_tools::confinement::{SandboxMode, hint, label};

pub use vivianne_context::file_ref::Stop;

const FILES: usize = 8;
const CHATS: usize = 5;

/// What is being typed at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Byte offset of its `@` or `/` in the message.
    pub start: usize,
    pub query: String,
    pub quoted: bool,
    pub command: bool,
}

/// The token ending at byte `cursor`: a `/` command only as the whole message, an `@` mention anywhere.
#[must_use]
pub fn token(text: &str, cursor: usize) -> Option<Token> {
    let before = text.get(..cursor)?;
    if let Some(query) = before.strip_prefix('/')
        && !query.contains(char::is_whitespace)
    {
        return Some(Token {
            start: 0,
            query: query.to_owned(),
            quoted: false,
            command: true,
        });
    }
    let line = before.rfind('\n').map_or(0, |i| i + 1);
    let at = file_ref::active_at_token(&before[line..], cursor - line)?;
    Some(Token {
        start: cursor - at.prefix.len(),
        query: at.query,
        quoted: at.quoted,
        command: false,
    })
}

/// What a command does: always something the app already has a control for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Mode(Mode),
    Thinking(Thinking),
    Sandbox(SandboxMode),
    Attach,
    Export,
    NewThread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Files,
    Chats,
    /// The slash commands of the coding agent in use: its own, and those of its plugins and skills.
    Agent,
    Commands,
}

impl Group {
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Chats => "Conversations",
            Self::Agent => "From the agent",
            Self::Commands => "Commands",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pick {
    pub group: Group,
    pub label: String,
    pub detail: String,
    /// Replaces the token; empty for a command.
    pub insert: String,
    pub command: Option<Command>,
}

/// Every command: its name, a line about it, and what it does. Modes and levels are core's own lists (R1.6).
fn all_commands() -> impl Iterator<Item = (String, String, Command)> {
    let modes = Mode::ALL.map(|mode| {
        let name = format!("{mode:?}").to_lowercase();
        (name, mode.hint().to_owned(), Command::Mode(mode))
    });
    let levels = Thinking::ALL.map(|level| {
        let effort = level.effort().unwrap_or("off");
        (
            format!("think-{effort}"),
            format!("Thinking: {effort}"),
            Command::Thinking(level),
        )
    });
    let actions = [
        ("file", "Attach files", Command::Attach),
        (
            "export",
            "Save this conversation to a file, secrets removed",
            Command::Export,
        ),
        ("new", "Start a new conversation", Command::NewThread),
    ]
    .map(|(name, detail, command)| (name.to_owned(), detail.to_owned(), command));
    let access = SandboxMode::ALL.map(|mode| {
        let name = label(mode).to_lowercase().replace(' ', "-");
        (
            name,
            format!("File access: {}", hint(mode)),
            Command::Sandbox(mode),
        )
    });
    modes.into_iter().chain(levels).chain(access).chain(actions)
}

/// Whether `name` holds the letters of `query` (already lower case) in order.
fn holds(name: &str, query: &str) -> bool {
    let name = name.to_lowercase();
    let mut rest = name.chars();
    query.chars().all(|q| rest.any(|c| c == q))
}

/// A coding agent's commands that fit the query. Picking one writes `/name` into the message, to be finished and
/// sent: the agent runs it.
#[must_use]
pub fn agent_commands(query: &str, offered: &[AgentCommand]) -> Vec<Pick> {
    let query = query.to_lowercase();
    let mut found: Vec<_> = offered.iter().filter(|c| holds(&c.name, &query)).collect();
    found.sort_by_key(|c| !c.name.to_lowercase().starts_with(&query));
    found
        .into_iter()
        .map(|c| Pick {
            group: Group::Agent,
            label: format!("/{}", c.name),
            detail: match &c.hint {
                Some(hint) => format!("{hint} · {}", c.description),
                None => c.description.clone(),
            },
            insert: format!("/{}", c.name),
            command: None,
        })
        .collect()
}

/// The commands whose name holds the query's letters in order, those starting with it first.
#[must_use]
pub fn commands(query: &str) -> Vec<Pick> {
    let query = query.to_lowercase();
    let mut found: Vec<_> = all_commands()
        .filter(|(name, ..)| holds(name, &query))
        .collect();
    found.sort_by_key(|(name, ..)| !name.starts_with(&query));
    found
        .into_iter()
        .map(|(name, detail, command)| Pick {
            group: Group::Commands,
            label: format!("/{name}"),
            detail,
            insert: String::new(),
            command: Some(command),
        })
        .collect()
}

/// Mentions for one conversation in one project.
#[derive(Clone)]
pub struct Completer {
    files: Option<Arc<WorkspaceSearch>>,
    folder: String,
    thread: String,
}

impl std::fmt::Debug for Completer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Completer")
            .field("folder", &self.folder)
            .finish_non_exhaustive()
    }
}

impl Completer {
    #[must_use]
    pub fn new(folder: &Path, thread: &str) -> Self {
        let config = file_ref::Config {
            max_results: FILES,
            ..file_ref::Config::default()
        };
        Self {
            files: WorkspaceSearch::new(folder, config).ok().map(Arc::new),
            folder: folder.display().to_string(),
            thread: thread.to_owned(),
        }
    }

    /// Files first, then conversations; either can be missing without the other. Walks the disk: call it off the UI.
    #[must_use]
    pub fn mentions(&self, token: &Token, stop: &Stop) -> Vec<Pick> {
        let files = self
            .files
            .as_ref()
            .and_then(|search| search.list(&token.query, stop).ok())
            .unwrap_or_default();
        let mut picks: Vec<Pick> = files
            .into_iter()
            .take(FILES)
            .filter_map(|file| {
                let insert = file_ref::format_file_mention(&file, token.quoted)?;
                let folder = file.kind == Kind::Directory;
                Some(Pick {
                    group: Group::Files,
                    label: if folder {
                        format!("{}/", file.path)
                    } else {
                        file.path
                    },
                    detail: if folder { "folder" } else { "" }.to_owned(),
                    insert,
                    command: None,
                })
            })
            .collect();
        // `@"` searches files only.
        if token.quoted {
            return picks;
        }
        let chats = crate::thread_refs::candidates(&self.thread, &self.folder, &token.query, CHATS);
        picks.extend(chats.unwrap_or_default().into_iter().map(|chat| Pick {
            group: Group::Chats,
            label: chat.label,
            detail: if chat.same_workspace {
                String::new()
            } else {
                chat.cwd.unwrap_or_default()
            },
            insert: chat.mention,
            command: None,
        }));
        picks
    }
}

/// The message with the token replaced by `insert`, and where the cursor goes. A space follows, except after an open
/// folder (so the next name can be typed) and where one already follows.
#[must_use]
pub fn apply(text: &str, token: &Token, cursor: usize, insert: &str) -> (String, usize) {
    let (before, after) = (&text[..token.start], &text[cursor..]);
    let open = insert.ends_with('/');
    let space = !insert.is_empty() && !open && !after.starts_with(char::is_whitespace);
    let space = if space { " " } else { "" };
    let at = before.len() + insert.len() + space.len();
    (format!("{before}{insert}{space}{after}"), at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_a_command_only_as_the_whole_message_and_a_mention_anywhere() {
        let at = |text: &str| token(text, text.len());
        assert!(at("/pl").is_some_and(|t| t.command && t.query == "pl"));
        assert!(at("run /pl").is_none() && at("/plan it").is_none());
        assert!(at("line\nsee @sr").is_some_and(|t| t.start == 9 && t.query == "sr" && !t.command));
        assert!(at("me@host").is_none());
        assert!(at("@\"my fi").is_some_and(|t| t.quoted && t.query == "my fi"));
    }

    #[test]
    fn an_agents_commands_are_found_by_letters_and_written_into_the_message() {
        let command = |name: &str| AgentCommand {
            name: name.to_owned(),
            description: "does it".to_owned(),
            hint: None,
        };
        let offered = [
            command("compact"),
            command("plugin:review"),
            command("init"),
        ];
        let found = agent_commands("PL", &offered);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].insert, "/plugin:review");
        assert!(found[0].command.is_none(), "the agent runs it, not the app");
        assert_eq!(agent_commands("", &offered).len(), 3);
    }

    #[test]
    fn a_pick_replaces_the_token_and_places_the_cursor() {
        let text = "see @sr and more";
        let found = token(text, 7).expect("token");
        assert_eq!(
            apply(text, &found, 7, "@src/lib.rs"),
            ("see @src/lib.rs and more".to_owned(), 15)
        );
        let end = token("@sr", 3).expect("token");
        assert_eq!(apply("@sr", &end, 3, "@a.rs"), ("@a.rs ".to_owned(), 6));
        assert_eq!(apply("@sr", &end, 3, "@src/"), ("@src/".to_owned(), 5));
    }

    #[test]
    fn commands_match_letters_in_order_with_prefixes_first() {
        let labels = |q: &str| commands(q).into_iter().map(|p| p.label).collect::<Vec<_>>();
        assert_eq!(labels("pl"), ["/plan"]);
        assert_eq!(labels("a")[..2], ["/ask", "/auto"]);
        assert!(labels("zzz").is_empty());
        assert_eq!(
            labels("").len(),
            Mode::ALL.len() + Thinking::ALL.len() + SandboxMode::ALL.len() + 3
        );
        assert_eq!(labels("full"), ["/full-access"]);
    }

    #[test]
    fn files_of_the_project_are_offered_for_a_mention() {
        let dir = std::env::temp_dir().join(format!("viv-mentions-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src").join("lib.rs"), "x").unwrap();
        std::fs::write(dir.join("readme.md"), "x").unwrap();
        let completer = Completer::new(&dir, "mentions-test");
        let found = token("@lib", 4).expect("token");
        let quoted = Token {
            quoted: true,
            ..found
        };
        let picks = completer.mentions(&quoted, &Stop::new());
        assert!(
            picks.iter().any(|p| p.insert == "@\"src/lib.rs\""),
            "{picks:?}"
        );
        assert!(picks.iter().all(|p| p.group == Group::Files));
        let _ = std::fs::remove_dir_all(dir);
    }
}
