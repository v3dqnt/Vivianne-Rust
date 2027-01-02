//! The profiler: what kind of request a run is serving, and what follows from that.
//!
//! At the start of a run the person's request is sorted into one category (a bug fix, a migration, a presentation, an
//! email, a proof…). The category does two things:
//! - **Tools.** Its group's profile hides tool families that cannot help (the debugger for an email, the computer for a
//!   refactor), so the model reads fewer tool definitions and picks from the ones that matter. Core tools are never
//!   hidden, and nothing is hidden when the sort is unsure.
//! - **Guidance.** The [`library`] is a store of nudges and checks, each tagged with the categories and the moment it
//!   is for. The profiler pulls only the few that fit this request at each moment (the start, after edits, after a
//!   failure, at the finish) and hands them to the agent as reminders, so a large store costs a run only what it uses.
//!
//! The sort asks Jev, then Laya, when one is there and sure, else keyword rules; under test, only the rules.

pub mod library;

use std::time::Duration;

use serde::Deserialize;
use vivianne_core::{Message, Role, ToolCall};

pub use library::{Library, Moment};

static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns the general advice on or off (the `profilerAdvice` setting; off by default).
pub fn set_advice(on: bool) {
    ADVICE.store(on, std::sync::atomic::Ordering::Relaxed);
}

static ADVICE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Turns the profiler on or off (the `profilerEnabled` setting; a beta, off by default).
pub fn set_enabled(on: bool) {
    ON.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Whether the profiler runs.
#[must_use]
pub fn on() -> bool {
    // The agent's own tests script every message; guidance would change them, so it is tested here instead.
    !cfg!(test) && ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// One kind of request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    pub id: &'static str,
    pub group: Group,
    /// Words that point to it, lower case; a word starting with a space matches only at a word's start.
    words: &'static [&'static str],
}

/// What each category is, in a sentence: what System One models choose between.
#[must_use]
pub fn about(id: &str) -> &'static str {
    match id {
        "bugfix" => {
            "Something is broken, crashing or giving errors, and the person wants it fixed."
        }
        "testing" => "Writing, fixing or running automated tests for code.",
        "migration" => {
            "Moving code or data from one framework, library, version or system to another, or upgrading dependencies."
        }
        "refactor" => "Restructuring or cleaning up existing code without changing what it does.",
        "performance" => "Making code faster or use less memory, or measuring its speed.",
        "security" => {
            "Finding or fixing security problems in code: vulnerabilities, leaks, unsafe input handling."
        }
        "review" => "Reviewing a code change or pull request and reporting problems.",
        "devops" => "Builds, CI pipelines, deployments, containers or cloud infrastructure.",
        "explain" => {
            "A question about how some code works; the person wants an explanation, not changes."
        }
        "feature" => {
            "Building new functionality in software: a feature, page, endpoint or component."
        }
        "presentation" => "Making slides or a presentation deck.",
        "document" => "Writing a document such as a report, letter, memo, proposal or Word file.",
        "spreadsheet" => "Creating or editing a spreadsheet, Excel file or CSV data.",
        "email" => "Writing, replying to or sending an email message to someone.",
        "upload" => "Uploading or sharing files to a drive, cloud folder or website.",
        "erp" => {
            "Doing business bookkeeping in ERP, accounting or CRM software such as Odoo, SAP or Salesforce: invoices, bills, payments, orders, stock, timesheets, customer records."
        }
        "computer" => "Operating apps on this computer by clicking and typing in their windows.",
        "research" => "Finding information, comparing options or summarising sources.",
        "math" => "A mathematics problem: a calculation, equation or proof.",
        "science" => "A question in physics, chemistry, biology or another natural science.",
        "data" => "Analysing a dataset: statistics, charts, notebooks.",
        "general" => "Small talk, thanks, or anything that fits none of the other kinds.",
        _ => "",
    }
}

/// The families of categories, which share a tool profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Code,
    Work,
    Science,
    General,
}

impl Group {
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::Work => "work",
            Self::Science => "science",
            Self::General => "general",
        }
    }
}

const fn cat(id: &'static str, group: Group, words: &'static [&'static str]) -> Category {
    Category { id, group, words }
}

/// Every category, most specific first within each group.
pub const CATEGORIES: &[Category] = &[
    cat(
        "bugfix",
        Group::Code,
        &[
            "bug",
            "fix",
            "broken",
            "crash",
            "error",
            "fails",
            "failing",
            "panic",
            "exception",
            "doesn't work",
            "not working",
            "regression",
            "stack trace",
            "traceback",
        ],
    ),
    cat(
        "testing",
        Group::Code,
        &[
            "test",
            "tests",
            "coverage",
            "unit test",
            "e2e",
            "flaky",
            "assert",
            "spec",
        ],
    ),
    cat(
        "migration",
        Group::Code,
        &[
            "migrate",
            "migration",
            "upgrade",
            "port ",
            "porting",
            "move from",
            "convert",
            "rewrite in",
            "bump",
            "deprecat",
        ],
    ),
    cat(
        "refactor",
        Group::Code,
        &[
            "refactor",
            "clean up",
            "cleanup",
            "simplify",
            "restructure",
            "rename",
            "extract",
            "dedupe",
            "tidy",
        ],
    ),
    cat(
        "performance",
        Group::Code,
        &[
            "slow",
            "faster",
            "performance",
            "optimi",
            "latency",
            "memory leak",
            "profil",
            "benchmark",
        ],
    ),
    cat(
        "security",
        Group::Code,
        &[
            "security",
            "vulnerab",
            "cve",
            "injection",
            "xss",
            "auth bypass",
            "audit",
            "secret",
            "leak",
        ],
    ),
    cat(
        "review",
        Group::Code,
        &["review", "pull request", " pr ", "diff", "code review"],
    ),
    cat(
        "devops",
        Group::Code,
        &[
            "deploy",
            "ci ",
            "pipeline",
            "docker",
            "kubernetes",
            "github action",
            "build fails",
            "release",
            "terraform",
        ],
    ),
    cat(
        "explain",
        Group::Code,
        &[
            "explain",
            "how does",
            "what does",
            "walk me through",
            "understand",
            "where is",
            "why does",
        ],
    ),
    cat(
        "feature",
        Group::Code,
        &[
            "add",
            "build",
            "implement",
            "create a",
            "new feature",
            "support for",
            "make it",
            "endpoint",
            "component",
            "page",
        ],
    ),
    cat(
        "presentation",
        Group::Work,
        &[
            "presentation",
            "slides",
            "slide deck",
            "deck",
            "pptx",
            "powerpoint",
            "keynote",
            "pitch",
        ],
    ),
    cat(
        "document",
        Group::Work,
        &[
            "word document",
            "docx",
            "report",
            "memo",
            "letter",
            "proposal",
            "contract",
            "write up",
            "essay",
            "resume",
            "cv",
        ],
    ),
    cat(
        "spreadsheet",
        Group::Work,
        &[
            "spreadsheet",
            "excel",
            "xlsx",
            "csv",
            "pivot",
            "formula",
            "budget sheet",
        ],
    ),
    cat(
        "email",
        Group::Work,
        &[
            "email",
            "e-mail",
            "mail to",
            "reply to",
            "inbox",
            "send a message",
            "follow up with",
            "outlook",
            "gmail",
        ],
    ),
    cat(
        "upload",
        Group::Work,
        &[
            "upload",
            "share the file",
            "send the file",
            "attach",
            "drive",
            "dropbox",
            "sharepoint",
            "onedrive",
        ],
    ),
    cat(
        "erp",
        Group::Work,
        &[
            "erp",
            "sap",
            "odoo",
            "netsuite",
            "invoice",
            "purchase order",
            "crm",
            "salesforce",
            "hubspot",
            "ledger entry",
            "timesheet",
        ],
    ),
    cat(
        "computer",
        Group::Work,
        &[
            "click",
            "open the app",
            "on my computer",
            "desktop",
            "fill in the form",
            "fill out",
            "screen",
            "window",
            "settings app",
        ],
    ),
    cat(
        "research",
        Group::Work,
        &[
            "research",
            "find out",
            "look up",
            "compare",
            "sources",
            "summarize",
            "summarise",
            "market",
        ],
    ),
    cat(
        "math",
        Group::Science,
        &[
            "prove",
            "proof",
            "equation",
            "integral",
            "derivative",
            "solve for",
            "theorem",
            "probability",
            "matrix",
            "calculate",
            "lemma",
        ],
    ),
    cat(
        "science",
        Group::Science,
        &[
            "physics",
            "chemistry",
            "biology",
            "experiment",
            "hypothesis",
            "molecule",
            "simulation",
            "units",
            "reaction",
            "dataset",
        ],
    ),
    cat(
        "data",
        Group::Science,
        &[
            "analy",
            "statistic",
            "regression",
            "plot",
            "chart",
            "notebook",
            "pandas",
            "correlation",
            "visuali",
        ],
    ),
    cat("general", Group::General, &[]),
];

/// The category called `id`.
#[must_use]
pub fn category(id: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|c| c.id == id)
}

/// The least a sort must be sure of before any tool is hidden.
const SURE: f64 = 0.7;
const WAIT: Duration = Duration::from_millis(400);

/// What the profiler made of a request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile {
    pub category: &'static Category,
    pub confidence: f64,
    pub by: &'static str,
}

/// The category the keyword rules give `request`, and how sure they are.
#[must_use]
pub fn by_rules(request: &str) -> (&'static Category, f64) {
    let text = format!(" {} ", request.to_lowercase());
    let mut best: Option<(&Category, usize)> = None;
    for c in CATEGORIES {
        let hits = c.words.iter().filter(|w| text.contains(*w)).count();
        if hits > 0 && best.is_none_or(|(_, h)| hits > h) {
            best = Some((c, hits));
        }
    }
    match best {
        // Two words agreeing is a sort; one is a guess.
        Some((c, hits)) => (c, if hits >= 2 { 0.8 } else { 0.55 }),
        #[allow(clippy::expect_used)] // "general" is in the built-in list, a test checks it
        None => (category("general").expect("general is listed"), 0.5),
    }
}

/// The category of `request`: Jev's answer when it is sure, else the rules'.
pub async fn classify(request: &str) -> Profile {
    let (rule, sure) = by_rules(request);
    let rules = Profile {
        category: rule,
        confidence: sure,
        by: "rules",
    };
    if cfg!(test) {
        return rules;
    }
    for asked in [jev(request).await, laya(request).await] {
        if let Some(p) = asked.filter(|p| p.confidence >= SURE) {
            return settle(p, rules);
        }
    }
    rules
}

/// A model's sort, unless the rules have strong evidence (two or more of a category's words) for another category:
/// a model can be sure and wrong, as Laya was putting an Odoo invoice under email.
#[must_use]
pub fn settle(model: Profile, rules: Profile) -> Profile {
    if rules.confidence >= SURE && rules.category.id != model.category.id {
        rules
    } else {
        model
    }
}

/// The question Laya is asked: one choice among the categories, each described in a sentence.
#[must_use]
pub fn laya_questions() -> serde_json::Value {
    let criteria: serde_json::Map<String, serde_json::Value> = CATEGORIES
        .iter()
        .map(|c| {
            (
                c.id.to_owned(),
                serde_json::Value::String(about(c.id).to_owned()),
            )
        })
        .collect();
    serde_json::json!({ "category": { "type": "choice", "instructions": "What kind of request is this?", "criteria": criteria } })
}

async fn laya(request: &str) -> Option<Profile> {
    if !vivianne_ai::ai::laya::installed() || !vivianne_ai::ai::laya::enabled().await {
        return None;
    }
    let text: String = request.chars().take(4_000).collect();
    let answers = vivianne_ai::ai::laya::ask(&text, laya_questions(), WAIT).await?;
    let choice = answers.pointer("/category/choice")?.as_str()?;
    let p = answers
        .pointer(&format!("/category/probabilities/{choice}"))
        .and_then(serde_json::Value::as_f64)
        .unwrap_or(0.0);
    Some(Profile {
        category: category(choice)?,
        confidence: p,
        by: "laya",
    })
}

async fn jev(request: &str) -> Option<Profile> {
    #[derive(Deserialize)]
    struct Answer {
        category: String,
        #[serde(default)]
        confidence: f64,
    }
    if !vivianne_ai::ai::jev::available().await {
        return None;
    }
    let ids: Vec<&str> = CATEGORIES.iter().map(|c| c.id).collect();
    let schema = serde_json::json!({
        "type": "object",
        "properties": {
            "category": { "type": "string", "enum": ids, "description": format!("What kind of request this is. {}", CATEGORIES.iter().map(|c| format!("{}: {}", c.id, about(c.id))).collect::<Vec<_>>().join(" ")) },
            "confidence": { "type": "number", "minimum": 0, "maximum": 1 }
        },
        "required": ["category"]
    });
    let text: String = request.chars().take(4_000).collect();
    let a = tokio::time::timeout(WAIT, vivianne_ai::ai::jev::decide::<Answer>(schema, &text))
        .await
        .ok()??;
    Some(Profile {
        category: category(&a.category)?,
        confidence: a.confidence,
        by: "jev",
    })
}

/// Tools no profile hides: reading, searching, editing, the shell, asking, planning, skills and memory.
const CORE: &[&str] = &[
    "read",
    "write",
    "edit",
    "shell",
    "grep",
    "glob",
    "ls",
    "ask",
    "present_plan",
    "skill",
    "remember",
    "path",
    "outline",
];

/// Families of tools, by name: an exact name, or a prefix ending in `*`.
const CODE_INTEL: &[&str] = &[
    "lsp",
    "lsp_edit",
    "diagnostics",
    "debug",
    "debug_run",
    "code_search",
    "repo_overview",
    "repo_clone",
];
const SUBAGENTS: &[&str] = &["open_hive", "team_task_*"];
const AUTOMATION: &[&str] = &[
    "schedule_*",
    "create_automation",
    "delete_automation",
    "list_automations",
    "set_automation_enabled",
];
const DOCUMENTS: &[&str] = &["create_document", "edit_document", "inspect_document"];
const COMPUTER: &[&str] = &["computer*"];
const TERMINALS: &[&str] = &["terminal_*"];

/// What `category`'s profile hides.
#[must_use]
pub fn hidden_families(category: &Category) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    match category.group {
        Group::Code => {
            out.extend(DOCUMENTS);
            out.extend(COMPUTER);
            out.extend(AUTOMATION);
        }
        Group::Work => {
            out.extend(CODE_INTEL);
            out.extend(SUBAGENTS);
            out.extend(TERMINALS);
            if !matches!(category.id, "computer" | "email" | "upload" | "erp") {
                out.extend(COMPUTER);
            }
        }
        Group::Science => {
            out.extend(CODE_INTEL);
            out.extend(SUBAGENTS);
            out.extend(COMPUTER);
            out.extend(AUTOMATION);
        }
        Group::General => {}
    }
    if category.group == Group::Code
        && !matches!(
            category.id,
            "migration" | "refactor" | "feature" | "testing"
        )
    {
        out.extend(SUBAGENTS);
    }
    out
}

fn matches_family(name: &str, family: &str) -> bool {
    family
        .strip_suffix('*')
        .map_or(name == family, |prefix| name.starts_with(prefix))
}

/// Whether `profile` hides the tool `name`.
#[must_use]
pub fn hides(profile: &Profile, name: &str) -> bool {
    profile.confidence >= SURE
        && !CORE.contains(&name)
        && hidden_families(profile.category)
            .iter()
            .any(|f| matches_family(name, f))
}

/// The request a run serves: the person's latest message that is not a reminder or other context.
#[must_use]
pub fn request(history: &[Message]) -> Option<&str> {
    history
        .iter()
        .rev()
        .find(|m| m.role == Role::User && m.context.is_none())
        .map(|m| m.text.as_str())
}

use library::EDITING;
/// The most guidance messages one run gets.
const MOST: usize = 6;
/// Shell commands that commit, push or open a pull request.
const COMMITTING: &str = r"git\s+(commit|push)|gh\s+pr\s+create";

/// Whether a failed call only says it was rejected before running, a tool is missing, or there was nothing to run.
fn lookup_failure(output: &str) -> bool {
    #[allow(clippy::expect_used)] // a fixed pattern, checked by the tests
    static MISSING: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)^error: (invalid arguments:|unknown tool|justification must)|command not found|is not recognized as|CommandNotFoundException|no module named '?(ruff|flake8|pylint|pytest|mypy|pyflakes|pycodestyle)\b|could not find files for the given pattern|no tests ran|collected 0 items",
        )
        .expect("valid")
    });
    MISSING.is_match(output)
}

/// Whether the project at `root` has a linter set up, by the files that configure one.
#[must_use]
pub fn has_linter(root: &std::path::Path) -> bool {
    const FILES: &[&str] = &[
        "Cargo.toml",
        "ruff.toml",
        ".ruff.toml",
        ".flake8",
        ".pylintrc",
        ".golangci.yml",
        ".golangci.yaml",
        ".rubocop.yml",
        "biome.json",
        ".eslintrc",
        ".eslintrc.js",
        ".eslintrc.json",
        ".eslintrc.cjs",
        "eslint.config.js",
        "eslint.config.mjs",
        "eslint.config.ts",
        "phpstan.neon",
    ];
    let mentions = |file: &str, words: &[&str]| {
        std::fs::read_to_string(root.join(file)).is_ok_and(|t| words.iter().any(|w| t.contains(w)))
    };
    FILES.iter().any(|f| root.join(f).is_file())
        || mentions(
            "pyproject.toml",
            &["[tool.ruff", "[tool.pylint", "[tool.flake8"],
        )
        || mentions("setup.cfg", &["[flake8"])
        || mentions("package.json", &["\"lint\"", "\"eslint\""])
}

/// What the profiler knows about one run.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)] // independent flags of one run
pub struct Run {
    pub profile: Profile,
    request: String,
    /// What the run did, for the library's checks: each call's name and arguments, and whether it failed.
    done: Vec<(String, String, bool)>,
    /// The tools offered to the agent.
    tools: Vec<String>,
    spoke: std::collections::HashSet<String>,
    messages: usize,
    edited_since_said: bool,
    committed_since_said: bool,
    /// System One's answer to "does the reply say the work is done?", set at the finish.
    pub claimed: bool,
    /// Whether the project has a linter set up ([`has_linter`]).
    pub linter: bool,
    /// Whether general advice is said too, not only what the run's own work triggers.
    pub advice: bool,
}

impl Run {
    #[must_use]
    pub fn new(profile: Profile, request: &str, tools: Vec<String>) -> Self {
        Self {
            profile,
            request: request.to_owned(),
            done: Vec::new(),
            tools,
            spoke: std::collections::HashSet::new(),
            messages: 0,
            edited_since_said: false,
            committed_since_said: false,
            claimed: false,
            linter: false,
            advice: ADVICE.load(std::sync::atomic::Ordering::Relaxed),
        }
    }

    /// The calls a step made and what came back.
    pub fn saw(&mut self, calls: &[ToolCall], results: &[Message]) {
        #[allow(clippy::expect_used)] // a fixed pattern
        static COMMIT: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(COMMITTING).expect("valid"));
        for call in calls {
            let failed = results.iter().any(|m| {
                m.tool_call_id.as_deref() == Some(call.id.as_str()) && m.failed == Some(true)
            });
            // A tool that is not installed, or a test runner that found nothing, is not a failed check.
            let failed = failed
                && !results.iter().any(|m| {
                    m.tool_call_id.as_deref() == Some(call.id.as_str()) && lookup_failure(&m.text)
                });
            let args = call.args.to_string();
            if !failed && call.name == "shell" && COMMIT.is_match(&args) {
                self.committed_since_said = true;
            }
            if EDITING.contains(&call.name.as_str()) {
                self.edited_since_said = true;
            }
            self.done.push((call.name.clone(), args, failed));
        }
    }

    /// Whether anything the run did changed files or failed: work worth checking.
    #[must_use]
    pub fn worked(&self) -> bool {
        self.done
            .iter()
            .any(|(n, _, f)| *f || EDITING.contains(&n.as_str()))
    }

    /// Whether the last step's calls had a failure.
    fn last_failed(&self, calls: usize) -> bool {
        self.done.iter().rev().take(calls).any(|(_, _, f)| *f)
    }

    /// The guidance for `moment`, from `library`, as one reminder; `None` when nothing fits or the run had its share.
    pub fn guidance(
        &mut self,
        library: &Library,
        moment: Moment,
        reply: &str,
        step_calls: usize,
    ) -> Option<String> {
        if self.messages >= MOST {
            return None;
        }
        // Small talk and unsorted requests get no request guidance; the checks on what the run did still apply.
        let general = self.profile.category.group == Group::General;
        if general && (moment == Moment::Start || !self.worked()) {
            return None;
        }
        match moment {
            Moment::Edit if !std::mem::take(&mut self.edited_since_said) => return None,
            Moment::Commit if !std::mem::take(&mut self.committed_since_said) => return None,
            Moment::Fail if !self.last_failed(step_calls) => return None,
            _ => {}
        }
        let facts = library::Facts {
            done: &self.done,
            reply,
            tools: &self.tools,
            claimed: self.claimed,
            linter: self.linter,
        };
        let picked: Vec<&library::Entry> = library
            .select(self.profile.category, moment, &self.request, &facts)
            .into_iter()
            .filter(|e| !self.spoke.contains(&e.id) && (self.advice || !e.is_advice()))
            .filter(|e| !general || !e.if_.is_empty())
            .take(library::PER_MESSAGE)
            .collect();
        if picked.is_empty() {
            return None;
        }
        self.messages += 1;
        let mut lines = Vec::new();
        for e in picked {
            self.spoke.insert(e.id.clone());
            lines.push(format!("- {}", e.say));
        }
        let head = match moment {
            Moment::Start => format!("[Guidance for this {} request:", self.profile.category.id),
            Moment::Finish => "[Before you finish:".to_owned(),
            Moment::Edit => "[After these edits:".to_owned(),
            Moment::Fail => "[That step failed:".to_owned(),
            Moment::Commit => "[Before this goes further:".to_owned(),
        };
        Some(format!("{head}\n{}]", lines.join("\n")))
    }

    /// Whether the guidance budget for this run is spent.
    #[must_use]
    pub fn spent(&self) -> bool {
        self.messages >= MOST
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_sort_into_their_kind() {
        let id = |r: &str| by_rules(r).0.id;
        assert_eq!(
            id("the login page crashes with a panic, fix the bug"),
            "bugfix"
        );
        assert_eq!(
            id("migrate the app from webpack to vite and upgrade react"),
            "migration"
        );
        assert_eq!(
            id("make a 10 slide deck as a pptx for the pitch"),
            "presentation"
        );
        assert_eq!(
            id("email the invoice to the client and attach the pdf"),
            "email"
        );
        assert_eq!(
            id("prove the theorem and solve for x in the equation"),
            "math"
        );
        assert_eq!(id("hello there"), "general");
    }

    #[test]
    fn a_run_gets_guidance_at_each_moment_once_and_within_its_share() {
        let lib = Library::from_files(&[]);
        let (cat, sure) = by_rules("the export crashes with a panic, fix the bug");
        let mut run = Run::new(
            Profile {
                category: cat,
                confidence: sure,
                by: "rules",
            },
            "the export crashes with a panic, fix the bug",
            Vec::new(),
        );
        run.advice = true;
        let start = run
            .guidance(&lib, Moment::Start, "", 0)
            .expect("start guidance");
        assert!(
            start.starts_with("[Guidance for this bugfix request") && start.contains("Reproduce"),
            "{start}"
        );
        assert_eq!(start.lines().count(), 1 + library::PER_MESSAGE);
        assert!(
            run.guidance(&lib, Moment::Edit, "", 0).is_none(),
            "nothing edited yet"
        );
        let edit = ToolCall {
            id: "1".into(),
            name: "edit".into(),
            args: serde_json::json!({ "path": "src/export.rs", "new_string": "x\n".repeat(20) }),
        };
        run.saw(&[edit], &[]);
        assert!(run.guidance(&lib, Moment::Edit, "", 1).is_some());
        let finish = run
            .guidance(&lib, Moment::Finish, "Fixed.", 0)
            .expect("no test ran");
        assert!(finish.contains("haven't shown the fix works"), "{finish}");
        assert!(
            run.guidance(&lib, Moment::Finish, "Fixed.", 0)
                .is_some_and(|t| !t.contains("haven't shown")),
            "each entry speaks once"
        );
        while run.guidance(&lib, Moment::Finish, "Fixed.", 0).is_some() {}
        assert!(run.spent() || run.guidance(&lib, Moment::Finish, "Fixed.", 0).is_none());
        assert!(run.messages <= MOST, "{MOST} messages a run at most");
    }

    #[test]
    fn every_category_is_described_and_strong_rules_overrule_a_sure_wrong_model() {
        assert!(CATEGORIES.iter().all(|c| !about(c.id).is_empty()));
        let (erp, sure) = by_rules("post this invoice in Odoo and mark it paid");
        assert_eq!((erp.id, sure >= SURE), ("erp", true));
        let rules = Profile {
            category: erp,
            confidence: sure,
            by: "rules",
        };
        let wrong = Profile {
            category: category("email").unwrap(),
            confidence: 1.0,
            by: "laya",
        };
        assert_eq!(settle(wrong, rules).category.id, "erp");
        let weak = Profile {
            category: category("feature").unwrap(),
            confidence: 0.55,
            by: "rules",
        };
        assert_eq!(
            settle(wrong, weak).category.id,
            "email",
            "a one-word guess does not overrule a model"
        );
    }

    #[test]
    fn a_sure_profile_hides_what_cannot_help_and_never_the_core() {
        let email = Profile {
            category: category("email").unwrap(),
            confidence: 0.9,
            by: "rules",
        };
        assert!(
            hides(&email, "lsp") && hides(&email, "debug_run") && hides(&email, "terminal_open")
        );
        assert!(
            !hides(&email, "computer_use") && !hides(&email, "shell") && !hides(&email, "read")
        );
        let fix = Profile {
            category: category("bugfix").unwrap(),
            confidence: 0.9,
            by: "rules",
        };
        assert!(hides(&fix, "create_document") && !hides(&fix, "lsp") && !hides(&fix, "task"));
        let unsure = Profile {
            confidence: 0.55,
            ..fix
        };
        assert!(
            !hides(&unsure, "create_document"),
            "an unsure sort hides nothing"
        );
        let general = Profile {
            category: category("general").unwrap(),
            confidence: 1.0,
            by: "rules",
        };
        assert!(!hides(&general, "lsp"));
    }

    #[test]
    fn a_missing_tool_is_not_a_failed_check() {
        assert!(lookup_failure(
            "exit 1\n'ruff' is not recognized as an internal or external command"
        ));
        assert!(lookup_failure(
            "exit 5\ncollected 0 items\nno tests ran in 0.01s"
        ));
        assert!(lookup_failure("No module named flake8"));
        assert!(lookup_failure(
            "error: justification must be a non-empty sentence"
        ));
        assert!(lookup_failure(
            "error: invalid arguments: missing required property \"sessionId\""
        ));
        assert!(!lookup_failure(
            "exit 1\nModuleNotFoundError: No module named 'cart'"
        ));
        assert!(!lookup_failure("exit 1\nAssertionError"));
    }

    #[test]
    fn general_advice_is_quiet_unless_asked_for() {
        let lib = Library::from_files(&[]);
        let request = "the export crashes with a panic, fix the bug";
        let (category, confidence) = by_rules(request);
        let mut run = Run::new(
            Profile {
                category,
                confidence,
                by: "rules",
            },
            request,
            Vec::new(),
        );
        assert_eq!(run.guidance(&lib, Moment::Start, "", 0), None);
    }
}
