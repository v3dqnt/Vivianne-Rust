//! The library of nudges and checks the profiler draws from.
//!
//! Each entry is one short piece of guidance, tagged with what it is for:
//! - `for`: category ids (`bugfix`), group ids (`code`, `work`, `science`), or `*` for every request;
//! - `on`: the moment it is said: `start`, `edit` (after the run changes files), `fail` (after a step fails) or `finish`;
//! - `words`: words in the request that make it more relevant; `weight` (1 to 5): how much it matters;
//! - `if` / `unless`: checks on what the run did, so an entry speaks only when it is needed. One check, or a list that
//!   must all hold (for `unless`: the entry is quiet when all hold). Regexes are case-insensitive. A check is one of:
//!   - `{"ran": re}`: a call whose arguments match succeeded; `{"ran_after_edit": re}`: one did since the last edit;
//!   - `{"last_failed": re}`: the latest call whose arguments match failed;
//!   - `{"called": re}`: a tool whose name matches was called; `{"has": re}`: such a tool is offered to the agent;
//!   - `{"wrote": re}`: an edit or write put matching text in a file; `{"touched": re}`: it changed a matching path;
//!   - `{"files": n}`: at least n files changed; `{"fails": n}`: at least n calls failed; `{"calls": n}`: n calls made;
//!   - `{"said": re}`: the reply at the finish; `{"asked": re}`: the request;
//!   - `{"lines": n}`: edits wrote at least n lines; `{"linter": true}`: the project has a linter set up;
//!   - `{"claimed": true}`: the reply says the work is done, fixed or passing (System One decides, at the finish).
//!
//! The built-in entries are in `library/*.json`, compiled in. People add their own as JSON arrays in
//! `~/.viv/agent/library/*.json`; an entry with a built-in's id replaces it. Projects cannot add entries: a repository's
//! text would reach the agent as guidance. Only the entries that fit a moment are read into the run, so the store can
//! grow large without the prompt growing.

use std::sync::{Arc, LazyLock, RwLock};

use regex::{Regex, RegexBuilder};
use serde::Deserialize;

use super::{CATEGORIES, Category};

/// The most entries one reminder carries.
pub const PER_MESSAGE: usize = 3;
/// An entry's text is cut to this, so one bad entry cannot flood the prompt.
const MOST_CHARS: usize = 400;

/// Tools that change files.
pub const EDITING: &[&str] = &[
    "edit",
    "write",
    "lsp_edit",
    "create_document",
    "edit_document",
];

const BUILT_IN: &[(&str, &str)] = &[
    ("quality.json", include_str!("library/quality.json")),
    ("escalation.json", include_str!("library/escalation.json")),
    ("code.json", include_str!("library/code.json")),
    ("work.json", include_str!("library/work.json")),
    ("science.json", include_str!("library/science.json")),
    ("general.json", include_str!("library/general.json")),
];

/// When an entry is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Moment {
    Start,
    Edit,
    Fail,
    /// Right after a step that committed, pushed or opened a pull request.
    Commit,
    Finish,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
enum CheckSpec {
    Ran(String),
    RanAfterEdit(String),
    LastFailed(String),
    Called(String),
    Has(String),
    Wrote(String),
    Touched(String),
    Files(usize),
    Fails(usize),
    Calls(usize),
    Said(String),
    Asked(String),
    Claimed(bool),
    Lines(usize),
    Linter(bool),
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum Checks {
    One(CheckSpec),
    All(Vec<CheckSpec>),
}

impl Checks {
    fn list(self) -> Vec<CheckSpec> {
        match self {
            Self::One(c) => vec![c],
            Self::All(v) => v,
        }
    }
}

/// A check, compiled.
#[derive(Debug, Clone)]
pub enum Check {
    Ran(Regex),
    RanAfterEdit(Regex),
    LastFailed(Regex),
    Called(Regex),
    Has(Regex),
    Wrote(Regex),
    Touched(Regex),
    Files(usize),
    Fails(usize),
    Calls(usize),
    Said(Regex),
    Asked(Regex),
    Claimed(bool),
    Lines(usize),
    Linter(bool),
}

#[derive(Debug, Clone, Deserialize)]
struct Raw {
    id: String,
    #[serde(rename = "for")]
    for_: Vec<String>,
    on: Moment,
    say: String,
    #[serde(default)]
    words: Vec<String>,
    #[serde(default = "one")]
    weight: u8,
    #[serde(rename = "if", default)]
    if_: Option<Checks>,
    #[serde(default)]
    unless: Option<Checks>,
}

const fn one() -> u8 {
    1
}

/// One nudge or check.
#[derive(Debug, Clone)]
pub struct Entry {
    pub id: String,
    /// The file it came from.
    pub file: String,
    pub for_: Vec<String>,
    pub on: Moment,
    pub say: String,
    pub words: Vec<String>,
    pub weight: u8,
    /// All must hold for the entry to speak.
    pub if_: Vec<Check>,
    /// When all hold, the entry stays quiet.
    pub unless: Vec<Check>,
}

impl Entry {
    /// Built-in advice with no condition on the run. It is left out unless advice is switched on: in a benchmark it
    /// cost tokens and changed no outcome. A person's own entries are always said.
    #[must_use]
    pub fn is_advice(&self) -> bool {
        self.if_.is_empty()
            && self.unless.is_empty()
            && BUILT_IN.iter().any(|(name, _)| *name == self.file)
    }
}

/// What a run has done, for the checks.
pub struct Facts<'a> {
    /// Each call's tool name, its arguments as JSON, and whether it failed.
    pub done: &'a [(String, String, bool)],
    pub reply: &'a str,
    /// The tools offered to the agent.
    pub tools: &'a [String],
    /// Whether the reply says the work is done (System One's answer, at the finish).
    pub claimed: bool,
    /// Whether the project has a linter set up.
    pub linter: bool,
}

fn path_of(args: &str) -> String {
    serde_json::from_str::<serde_json::Value>(args)
        .ok()
        .and_then(|v| {
            v["path"]
                .as_str()
                .or_else(|| v["file_path"].as_str())
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

impl Facts<'_> {
    fn edits(&self) -> impl Iterator<Item = &(String, String, bool)> {
        self.done
            .iter()
            .filter(|(n, _, f)| !f && EDITING.contains(&n.as_str()))
    }

    fn files(&self) -> usize {
        let mut paths: Vec<String> = self
            .edits()
            .map(|(_, a, _)| path_of(a))
            .filter(|p| !p.is_empty())
            .collect();
        paths.sort();
        paths.dedup();
        paths.len()
    }

    fn written_lines(&self) -> usize {
        self.edits()
            .filter_map(|(_, a, _)| serde_json::from_str::<serde_json::Value>(a).ok())
            .map(|v| {
                v["new_string"]
                    .as_str()
                    .or_else(|| v["content"].as_str())
                    .map_or(0, |t| t.lines().count())
            })
            .sum()
    }

    fn after_last_edit(&self) -> &[(String, String, bool)] {
        let last = self
            .done
            .iter()
            .rposition(|(n, _, f)| !f && EDITING.contains(&n.as_str()));
        last.map_or(self.done, |i| &self.done[i + 1..])
    }
}

fn compile(spec: CheckSpec) -> Result<Check, String> {
    let re = |s: &str| {
        RegexBuilder::new(s)
            .case_insensitive(true)
            .size_limit(1 << 20)
            .build()
            .map_err(|e| e.to_string())
    };
    Ok(match spec {
        CheckSpec::Ran(s) => Check::Ran(re(&s)?),
        CheckSpec::RanAfterEdit(s) => Check::RanAfterEdit(re(&s)?),
        CheckSpec::LastFailed(s) => Check::LastFailed(re(&s)?),
        CheckSpec::Called(s) => Check::Called(re(&s)?),
        CheckSpec::Has(s) => Check::Has(re(&s)?),
        CheckSpec::Wrote(s) => Check::Wrote(re(&s)?),
        CheckSpec::Touched(s) => Check::Touched(re(&s)?),
        CheckSpec::Files(n) => Check::Files(n),
        CheckSpec::Fails(n) => Check::Fails(n),
        CheckSpec::Calls(n) => Check::Calls(n),
        CheckSpec::Said(s) => Check::Said(re(&s)?),
        CheckSpec::Asked(s) => Check::Asked(re(&s)?),
        CheckSpec::Claimed(b) => Check::Claimed(b),
        CheckSpec::Lines(n) => Check::Lines(n),
        CheckSpec::Linter(b) => Check::Linter(b),
    })
}

impl Check {
    fn holds(&self, request: &str, facts: &Facts) -> bool {
        let ok =
            |re: &Regex, (_, args, failed): &(String, String, bool)| !failed && re.is_match(args);
        match self {
            Self::Ran(re) => facts.done.iter().any(|d| ok(re, d)),
            Self::RanAfterEdit(re) => facts.after_last_edit().iter().any(|d| ok(re, d)),
            Self::LastFailed(re) => facts
                .done
                .iter()
                .rev()
                .find(|(_, a, _)| re.is_match(a))
                .is_some_and(|(_, _, f)| *f),
            Self::Called(re) => facts.done.iter().any(|(name, _, _)| re.is_match(name)),
            Self::Has(re) => facts.tools.iter().any(|t| re.is_match(t)),
            Self::Wrote(re) => facts.edits().any(|(_, a, _)| re.is_match(a)),
            Self::Touched(re) => facts.edits().any(|(_, a, _)| re.is_match(&path_of(a))),
            Self::Files(n) => facts.files() >= *n,
            Self::Fails(n) => facts.done.iter().filter(|(_, _, f)| *f).count() >= *n,
            Self::Calls(n) => facts.done.len() >= *n,
            Self::Said(re) => re.is_match(facts.reply),
            Self::Asked(re) => re.is_match(request),
            Self::Claimed(b) => facts.claimed == *b,
            Self::Lines(n) => facts.written_lines() >= *n,
            Self::Linter(b) => facts.linter == *b,
        }
    }
}

impl Check {
    /// The check in words, for people reading the library.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::Ran(re) => format!("a call matching /{re}/ succeeded"),
            Self::RanAfterEdit(re) => {
                format!("a call matching /{re}/ succeeded after the last edit")
            }
            Self::LastFailed(re) => format!("the latest call matching /{re}/ failed"),
            Self::Called(re) => format!("a tool named /{re}/ was called"),
            Self::Has(re) => format!("a tool named /{re}/ is offered"),
            Self::Wrote(re) => format!("an edit wrote text matching /{re}/"),
            Self::Touched(re) => format!("an edit changed a path matching /{re}/"),
            Self::Files(n) => format!("{n} or more files changed"),
            Self::Fails(n) => format!("{n} or more calls failed"),
            Self::Calls(n) => format!("{n} or more calls made"),
            Self::Said(re) => format!("the reply matches /{re}/"),
            Self::Asked(re) => format!("the request matches /{re}/"),
            Self::Claimed(true) => "System One says the reply claims the work is done".to_owned(),
            Self::Claimed(false) => "the reply does not claim the work is done".to_owned(),
            Self::Lines(n) => format!("edits wrote {n} or more lines"),
            Self::Linter(true) => "the project has a linter set up".to_owned(),
            Self::Linter(false) => "the project has no linter set up".to_owned(),
        }
    }
}

fn known_tag(tag: &str) -> bool {
    tag == "*"
        || ["code", "work", "science", "general"].contains(&tag)
        || CATEGORIES.iter().any(|c| c.id == tag)
}

/// Reads one file's entries. Returns the entries that are well formed and a line for each that is not.
#[must_use]
pub fn parse(name: &str, text: &str) -> (Vec<Entry>, Vec<String>) {
    let raws: Vec<serde_json::Value> = match serde_json::from_str(text) {
        Ok(serde_json::Value::Array(a)) => a,
        Ok(_) => return (Vec::new(), vec![format!("{name}: not a JSON array")]),
        Err(e) => return (Vec::new(), vec![format!("{name}: {e}")]),
    };
    let mut out = Vec::new();
    let mut problems = Vec::new();
    for value in raws {
        let raw: Raw = match serde_json::from_value(value) {
            Ok(r) => r,
            Err(e) => {
                problems.push(format!("{name}: {e}"));
                continue;
            }
        };
        if let Some(bad) = raw.for_.iter().find(|t| !known_tag(t)) {
            problems.push(format!(
                "{name}: {} is for '{bad}', which is not a category",
                raw.id
            ));
            continue;
        }
        let all = |c: Option<Checks>| {
            c.map(Checks::list)
                .unwrap_or_default()
                .into_iter()
                .map(compile)
                .collect::<Result<Vec<_>, _>>()
        };
        let (Ok(if_), Ok(unless)) = (all(raw.if_), all(raw.unless)) else {
            problems.push(format!(
                "{name}: {} has a check that is not a valid regex",
                raw.id
            ));
            continue;
        };
        out.push(Entry {
            id: raw.id,
            file: name.to_owned(),
            for_: raw.for_,
            on: raw.on,
            say: raw.say.chars().take(MOST_CHARS).collect(),
            words: raw.words.into_iter().map(|w| w.to_lowercase()).collect(),
            weight: raw.weight.clamp(1, 5),
            if_,
            unless,
        });
    }
    (out, problems)
}

/// Every entry, indexed by moment.
#[derive(Debug, Default)]
pub struct Library {
    entries: Vec<Entry>,
    pub problems: Vec<String>,
}

impl Library {
    /// The built-in entries, then `extra` files as (name, text), later ids replacing earlier ones.
    #[must_use]
    pub fn from_files(extra: &[(String, String)]) -> Self {
        let mut lib = Self::default();
        let files = BUILT_IN
            .iter()
            .map(|(n, t)| ((*n).to_owned(), (*t).to_owned()))
            .chain(extra.iter().cloned());
        for (name, text) in files {
            let (entries, problems) = parse(&name, &text);
            lib.problems.extend(problems);
            for e in entries {
                lib.entries.retain(|old| old.id != e.id);
                lib.entries.push(e);
            }
        }
        lib
    }

    /// Every entry, in the order they were read.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries for `category` at `moment` whose checks pass, most relevant first.
    #[must_use]
    pub fn select(
        &self,
        category: &Category,
        moment: Moment,
        request: &str,
        facts: &Facts,
    ) -> Vec<&Entry> {
        let text = request.to_lowercase();
        let mut scored: Vec<(u32, &Entry)> = self
            .entries
            .iter()
            .filter(|e| e.on == moment)
            .filter_map(|e| {
                let fit = if e.for_.iter().any(|t| t == category.id) {
                    3
                } else if e.for_.iter().any(|t| t == category.group.id()) {
                    2
                } else if e.for_.iter().any(|t| t == "*") {
                    1
                } else {
                    return None;
                };
                Some((fit, e))
            })
            .filter(|(_, e)| e.if_.iter().all(|c| c.holds(request, facts)))
            .filter(|(_, e)| {
                e.unless.is_empty() || !e.unless.iter().all(|c| c.holds(request, facts))
            })
            .map(|(fit, e)| {
                let words = e.words.iter().filter(|w| text.contains(w.as_str())).count();
                let words = u32::try_from(words).unwrap_or(u32::MAX);
                (fit * 10 + u32::from(e.weight) * 3 + words * 4, e)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
        scored.into_iter().map(|(_, e)| e).collect()
    }
}

static LOADED: LazyLock<RwLock<Option<Arc<Library>>>> = LazyLock::new(|| RwLock::new(None));

/// The library: built in, plus the person's own files in `~/.viv/agent/library/`. Read once, then kept.
#[must_use]
pub fn shared() -> Arc<Library> {
    if let Some(lib) = LOADED
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .as_ref()
    {
        return lib.clone();
    }
    let dir = vivianne_ai::paths::viv_home_path(&["agent", "library"]);
    let mut extra = Vec::new();
    if !cfg!(test) {
        if let Ok(read) = std::fs::read_dir(&dir) {
            let mut paths: Vec<_> = read
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "json"))
                .collect();
            paths.sort();
            for p in paths.into_iter().take(200) {
                if std::fs::metadata(&p).is_ok_and(|m| m.len() <= 1 << 20) {
                    if let Ok(text) = std::fs::read_to_string(&p) {
                        extra.push((p.display().to_string(), text));
                    }
                }
            }
        }
    }
    let lib = Arc::new(Library::from_files(&extra));
    for p in &lib.problems {
        eprintln!("viv: guidance library: {p}");
    }
    *LOADED
        .write()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(lib.clone());
    lib
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiler::category;

    fn facts<'a>(done: &'a [(String, String, bool)], reply: &'a str) -> Facts<'a> {
        Facts {
            done,
            reply,
            tools: &[],
            claimed: false,
            linter: false,
        }
    }

    #[test]
    fn every_built_in_entry_is_well_formed_and_ids_are_unique() {
        let lib = Library::from_files(&[]);
        assert!(lib.problems.is_empty(), "{:?}", lib.problems);
        assert!(
            lib.len() >= 80,
            "the built-in library has {} entries",
            lib.len()
        );
        let mut ids: Vec<_> = lib.entries.iter().map(|e| e.id.as_str()).collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "two built-in entries share an id");
        for c in CATEGORIES {
            let start = lib.select(c, Moment::Start, "", &facts(&[], ""));
            assert!(
                !start.is_empty(),
                "{} has nothing to say at the start",
                c.id
            );
        }
    }

    #[test]
    fn a_finish_check_speaks_only_when_the_run_did_not_do_it() {
        let lib = Library::from_files(&[]);
        let fix = category("bugfix").unwrap();
        let none: Vec<(String, String, bool)> = vec![];
        let said = |done: &[(String, String, bool)]| {
            lib.select(fix, Moment::Finish, "fix the crash", &facts(done, "Fixed."))
                .iter()
                .any(|e| e.id == "bugfix-prove-fixed")
        };
        assert!(said(&none), "no test ran: it is said");
        let ran = vec![(
            "shell".to_owned(),
            r#"{"command":"cargo test -p app"}"#.to_owned(),
            false,
        )];
        assert!(!said(&ran), "a test ran and passed: it is not");
        let failed = vec![(
            "shell".to_owned(),
            r#"{"command":"cargo test"}"#.to_owned(),
            true,
        )];
        assert!(said(&failed), "a failing test run is not proof");
    }

    #[test]
    fn the_persons_own_entries_replace_and_add_and_bad_ones_are_reported() {
        let mine = r#"[
            {"id":"bugfix-prove-fixed","for":["bugfix"],"on":"finish","say":"mine"},
            {"id":"erp-sap","for":["erp"],"on":"start","say":"Use the SAP sandbox client 200.","words":["sap"],"weight":5},
            {"id":"bad","for":["nope"],"on":"start","say":"x"},
            {"id":"bad2","for":["*"],"on":"start","say":"x","if":{"ran":"("}}
        ]"#;
        let lib = Library::from_files(&[("mine.json".to_owned(), mine.to_owned())]);
        assert_eq!(lib.problems.len(), 2, "{:?}", lib.problems);
        let fix = category("bugfix").unwrap();
        let finish = lib.select(fix, Moment::Finish, "", &facts(&[], ""));
        assert_eq!(
            finish
                .iter()
                .find(|e| e.id == "bugfix-prove-fixed")
                .unwrap()
                .say,
            "mine"
        );
        let erp = lib.select(
            category("erp").unwrap(),
            Moment::Start,
            "post the invoice in sap",
            &facts(&[], ""),
        );
        assert_eq!(erp[0].id, "erp-sap", "its words and weight put it first");
    }

    fn call(name: &str, args: serde_json::Value, failed: bool) -> (String, String, bool) {
        (name.to_owned(), args.to_string(), failed)
    }

    fn fired(
        moment: Moment,
        request: &str,
        done: &[(String, String, bool)],
        claimed: bool,
    ) -> Vec<String> {
        let lib = Library::from_files(&[]);
        let tools: Vec<String> = [
            "diagnostics",
            "debug_run",
            "consult_advisor",
            "council_review",
        ]
        .map(str::to_owned)
        .to_vec();
        let facts = Facts {
            done,
            reply: "Fixed.",
            tools: &tools,
            claimed,
            linter: true,
        };
        let category = crate::profiler::by_rules(request).0;
        lib.select(category, moment, request, &facts)
            .into_iter()
            .map(|e| e.id.clone())
            .collect()
    }

    #[test]
    fn quality_checks_follow_what_the_run_did() {
        let lib = Library::from_files(&[]);
        assert!(lib.problems.is_empty(), "{:?}", lib.problems);
        let request = "fix the null pointer crash in the export";
        let edit = call(
            "edit",
            serde_json::json!({"path": "src/export.rs", "new_string": "x\n".repeat(20)}),
            false,
        );
        let test = call(
            "shell",
            serde_json::json!({"command": "cargo test export"}),
            false,
        );

        // Edited, never checked, and the reply claims it is done.
        let unchecked = fired(Moment::Finish, request, std::slice::from_ref(&edit), true);
        assert!(
            unchecked.contains(&"q-claim-unchecked".to_owned()),
            "{unchecked:?}"
        );
        assert!(
            unchecked.contains(&"q-lsp-diagnostics".to_owned()),
            "{unchecked:?}"
        );

        // Tested before the last edit: run them again. Tested after it: quiet.
        let stale = fired(
            Moment::Finish,
            request,
            &[edit.clone(), test.clone(), edit.clone()],
            false,
        );
        assert!(
            stale.contains(&"q-tests-after-last-edit".to_owned()),
            "{stale:?}"
        );
        let fresh = fired(Moment::Finish, request, &[edit.clone(), test.clone()], true);
        assert!(
            !fresh
                .iter()
                .any(|id| id == "q-tests-after-last-edit" || id == "q-claim-unchecked"),
            "{fresh:?}"
        );

        // Three failures: the advisor; the debugger once the same test fails twice.
        let fail = call(
            "shell",
            serde_json::json!({"command": "cargo test export"}),
            true,
        );
        let stuck = fired(
            Moment::Fail,
            request,
            &[fail.clone(), edit.clone(), fail.clone(), fail],
            false,
        );
        assert!(stuck.contains(&"esc-advisor-stuck".to_owned()), "{stuck:?}");
    }

    #[test]
    fn small_edits_and_projects_without_a_linter_are_left_alone() {
        let request = "fix the null pointer crash in the export";
        let done = [call(
            "edit",
            serde_json::json!({"path": "src/export.rs", "new_string": "x"}),
            false,
        )];
        let lib = Library::from_files(&[]);
        let tools = vec!["diagnostics".to_owned()];
        let facts = Facts {
            done: &done,
            reply: "Fixed.",
            tools: &tools,
            claimed: false,
            linter: false,
        };
        let category = crate::profiler::by_rules(request).0;
        let fired = lib.select(category, Moment::Finish, request, &facts);
        let quiet = ["q-lsp-diagnostics", "q-tests-for-change", "q-lint"];
        assert!(!fired.iter().any(|e| quiet.contains(&e.id.as_str())));
        assert!(!crate::profiler::has_linter(std::path::Path::new(
            "no/such/folder"
        )));
    }
}
