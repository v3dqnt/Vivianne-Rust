#![recursion_limit = "512"]
//! Agent tools. The read-and-search tools (`read`, `ls`, `grep`, `glob`,
//! `code_search`, `repo_clone`, `repo_overview`, `diagnostics`, `lsp`) are Vivianne's originals,
//! copied as they were (see the README here). `shell`, `write` and `edit` are
//! simple stand-ins until their originals are copied too.
//!
//! A tool is `name` + `execute(args, cwd) -> ToolResult`; the model-facing
//! definitions live in `schemas`, exactly as in the original app.

// The copied modules are marked `rustfmt::skip` so formatting never touches them.
#[rustfmt::skip]
pub mod builtin;
pub mod browser;
pub mod computer;
pub mod economy;
pub mod git;
mod grep;
pub mod jobs;
/// Installing language servers and debug adapters into `~/.viv/tools`.
pub mod langtools;
pub mod pack;
pub mod pictures;
pub mod present;
pub mod ptc;
mod read_many;
mod read_text;
pub mod reflect;
pub mod run_code;
pub mod screen;
pub mod secrets;
#[cfg(test)]
mod testing;
pub mod validate;
pub mod workdir;
#[rustfmt::skip]
pub mod code;
#[rustfmt::skip]
pub mod files;
#[rustfmt::skip]
pub mod confinement;
pub mod connections;
#[rustfmt::skip]
#[allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, clippy::expect_used, missing_debug_implementations)]
pub mod dap;
#[rustfmt::skip]
mod lsp;
pub mod schemas;
pub mod terminal;

mod simple;

use std::path::Path;

use serde_json::Value;

pub use builtin::{Tool, ToolResult};

/// A tool as the model sees it.
#[derive(Debug, Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

/// What a condition on a tool can look at: the model the next step will ask.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StepInfo {
    pub provider: String,
    pub model: String,
}

/// Decides, for each model step, whether a tool is offered and callable.
pub type Condition = std::sync::Arc<dyn Fn(&StepInfo) -> bool + Send + Sync>;

/// The set of tools one agent may use, and the folder they work in.
pub struct Toolbox {
    cwd: String,
    tools: Vec<Box<dyn Tool>>,
    /// Tools that are offered only while their condition holds, by name.
    conditions: std::collections::HashMap<String, Condition>,
    /// The step the conditions are judged against, set by the loop before each model call.
    step: std::sync::Mutex<StepInfo>,
    /// Where relative paths and commands start; the agent can move it inside the project.
    workdir: workdir::WorkingDirectory,
    /// The standing file mode `shell`, `write` and `edit` are held to.
    confinement: confinement::Confinement,
    /// Background work started from this box; cancelled when the box goes.
    jobs: jobs::Jobs,
    /// The shell command's default timeout in seconds, shared with the `shell` tool (see `set_shell_timeout`).
    shell_timeout: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// Whether the tools of the connected MCP servers are part of this box. The box a `run_code` program calls into is
    /// without them: a program must not reach a tool the person would have been asked about.
    mcp: bool,
    /// The experiment of fewer turns and smaller results (`economy`): off unless the person turned it on.
    economy: economy::Switch,
    /// The tunable layer of the tools, taken when the agent was built. `None` leaves every tool as its code says it is,
    /// and records nothing: only an agent that asks for it (`with_tuning`) takes part.
    tuning: Option<tuning::Tuning>,
}

impl std::fmt::Debug for Toolbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.tools.iter().map(|t| t.name()))
            .finish()
    }
}

/// R3.7: a result over the limit is kept aside and the model gets a preview and a handle. The tool that reads
/// the kept results is exempt, so it can page through one without making a new one.
fn capped(name: &str, mut result: ToolResult) -> ToolResult {
    if name != results::TOOL_NAME {
        // Secrets go first, so that neither the model nor the copy kept aside for a long result holds one.
        let content = std::mem::take(&mut result.content);
        let (hidden_text, hidden) = secrets::mask(&content);
        result.content = if hidden == 0 {
            results::cap(content)
        } else {
            let note = format!(
                "\n[{hidden} secret(s) were hidden from this result and are shown as {}.]",
                secrets::MARKER
            );
            results::cap(hidden_text.into_owned() + &note)
        };
    }
    result
}

impl Toolbox {
    /// An empty box working in `cwd`.
    #[must_use]
    pub fn new(cwd: &Path) -> Self {
        Self {
            cwd: cwd.to_string_lossy().into_owned(),
            tools: Vec::new(),
            conditions: std::collections::HashMap::new(),
            step: std::sync::Mutex::new(StepInfo::default()),
            workdir: workdir::WorkingDirectory::new(cwd),
            confinement: confinement::Confinement::default(),
            jobs: jobs::Jobs::default(),
            shell_timeout: std::sync::Arc::new(std::sync::atomic::AtomicU64::new(
                simple::DEFAULT_TIMEOUT_SECS,
            )),
            mcp: true,
            economy: economy::Switch::default(),
            tuning: None,
        }
    }

    /// Takes away every tool that reaches the network, and the connected MCP servers' tools: for a run that was not
    /// granted the network. A tool taken away is neither offered nor callable.
    pub fn without_network(&mut self) {
        self.mcp = false;
        let never: Condition = std::sync::Arc::new(|_| false);
        let names: Vec<String> = self
            .tools
            .iter()
            .map(|t| t.name().to_owned())
            .filter(|n| {
                // A command or a program can reach the network too, so a run without it has neither.
                n == "repo_clone"
                    || ["browser", "web", "fetch", "computer", "desktop", "download"]
                        .iter()
                        .any(|w| n.contains(w))
            })
            .collect();
        for name in names {
            self.conditions.insert(name, never.clone());
        }
    }

    /// Turns the experiment on or off (`economyTools`): the tools the model is shown and what they do change at once.
    pub fn set_economy(&self, on: bool) {
        self.economy.set(on);
    }

    /// The experiment's switch, to share with a box that is built from this one.
    #[must_use]
    pub fn economy(&self) -> &economy::Switch {
        &self.economy
    }

    /// Takes `switch` as this box's own, so that two boxes follow one setting (the inner box of `run_code`).
    #[must_use]
    pub fn with_economy(mut self, switch: economy::Switch) -> Self {
        self.economy = switch;
        self
    }

    /// An empty box working in `root` that shares an existing working directory (the inner box of `run_code`).
    #[must_use]
    pub fn with_directory(root: &Path, workdir: workdir::WorkingDirectory) -> Self {
        let mut toolbox = Self::new(root);
        toolbox.workdir = workdir;
        toolbox.mcp = false;
        toolbox
    }

    /// Where relative paths and commands start now, and the means to move it.
    #[must_use]
    pub fn working_directory(&self) -> &workdir::WorkingDirectory {
        &self.workdir
    }

    /// The default timeout of the `shell` tool, in seconds, for a call that gives none. The toolbox holds it, so the
    /// tool sees the change without being rebuilt.
    pub fn set_shell_timeout(&self, secs: u64) {
        self.shell_timeout
            .store(secs, std::sync::atomic::Ordering::Relaxed);
    }

    /// The standing file mode; set it to confine what commands and edits may write.
    #[must_use]
    pub fn confinement(&self) -> &confinement::Confinement {
        &self.confinement
    }

    /// The box's background jobs.
    #[must_use]
    pub fn jobs(&self) -> &jobs::Jobs {
        &self.jobs
    }

    /// The tools of a reviewer of someone else's change: it reads and searches the project and nothing else. No shell,
    /// no edits, no network, no connected servers, since what it reads in the change may try to make it use them.
    #[must_use]
    pub fn reviewing(root: &Path) -> Self {
        let mut toolbox = Self::new(root);
        toolbox.mcp = false;
        toolbox.confinement.set(confinement::SandboxMode::ReadOnly);
        let cwd = toolbox.cwd.clone();
        toolbox.add(builtin::ReadTool::new(cwd.clone()));
        toolbox.add(builtin::LsTool::new(cwd.clone()));
        toolbox.add(builtin::GrepTool::new(cwd.clone()));
        toolbox.add(builtin::GlobTool::new(cwd));
        toolbox.add(results::ReadToolResult);
        toolbox
    }

    /// The coding tools, working in `root`.
    #[must_use]
    pub fn coding(root: &Path) -> Self {
        Self::coding_under(root, confinement::Confinement::default())
    }

    /// [`Self::coding`] held to a standing mode someone else sets: a subagent's box follows its parent's.
    #[must_use]
    pub fn coding_under(root: &Path, standing: confinement::Confinement) -> Self {
        let mut toolbox = Self::new(root);
        toolbox.confinement = standing;
        let cwd = toolbox.cwd.clone();
        let workspace = simple::Workspace::new(root);
        let economy = toolbox.economy.clone();
        toolbox.add(builtin::ReadTool::new(cwd.clone()).with_economy(economy.clone()));
        toolbox.add(builtin::LsTool::new(cwd.clone()));
        toolbox.add(builtin::GrepTool::new(cwd.clone()));
        toolbox.add(builtin::CodeSearchTool::new(cwd.clone()));
        toolbox.add(builtin::GlobTool::new(cwd.clone()));
        toolbox.add(code::repo_tools::RepoCloneTool::new());
        toolbox.add(code::repo_tools::RepoOverviewTool::new(cwd.clone()));
        toolbox.add(builtin::DiagnosticsTool::new(cwd.clone()));
        toolbox.add(dap::DebugTool::new(cwd.clone(), false));
        toolbox.add(dap::DebugTool::new(cwd.clone(), true));
        toolbox.add(lsp::nav::LspTool::new(cwd.clone()));
        toolbox.add(lsp::nav::LspEditTool::new(cwd).confined(toolbox.confinement.clone()));
        toolbox.add(
            simple::Shell::new(workspace.clone())
                .with_default_timeout(toolbox.shell_timeout.clone())
                .confined(toolbox.confinement.clone())
                .with_economy(economy.clone())
                .with_jobs(toolbox.jobs.clone()),
        );
        toolbox.add(jobs::JobOutput(toolbox.jobs.clone()));
        toolbox.add(jobs::JobList(toolbox.jobs.clone()));
        toolbox.add(jobs::JobKill(toolbox.jobs.clone()));
        toolbox
            .add(simple::WriteFile::new(workspace.clone()).confined(toolbox.confinement.clone()));
        toolbox.add(
            simple::EditFile::new(workspace.clone())
                .confined(toolbox.confinement.clone())
                .with_verify(
                    simple::Shell::new(workspace)
                        .with_default_timeout(toolbox.shell_timeout.clone())
                        .confined(toolbox.confinement.clone()),
                    economy,
                ),
        );
        toolbox.add(results::ReadToolResult);
        toolbox.add(skill_tool::SkillTool::new(root));
        toolbox.add(present::Present::new(root));
        toolbox.add(screen::DesktopSteps);
        toolbox.add(screen::DesktopLook);
        toolbox.add(run_code::RunCode::with_directory(
            root,
            toolbox.workdir.clone(),
            toolbox.economy.clone(),
        ));
        toolbox.add(workdir::WorkingDirectoryTool::new(toolbox.workdir.clone()));
        let terminals =
            terminal::Terminals::new(root, toolbox.confinement.clone(), toolbox.jobs.clone());
        for kind in terminal::Kind::ALL {
            toolbox.add(terminal::TerminalTool(kind, terminals.clone()));
        }
        // Only where a LibreOffice is installed: a tool that cannot work is not offered.
        if files::office_pdf::tool::available() {
            toolbox.add(files::office_pdf::tool::ConvertToPdf::new(root));
        }
        toolbox
    }

    pub fn add(&mut self, tool: impl Tool + 'static) {
        self.tools.push(Box::new(tool));
    }

    /// Adds a tool that is offered, and callable, only on steps where `condition` holds (for a tool that suits one
    /// model and not another).
    pub fn add_when(&mut self, tool: impl Tool + 'static, condition: Condition) {
        self.conditions.insert(tool.name().to_owned(), condition);
        self.tools.push(Box::new(tool));
    }

    /// Says which step the conditions are judged against. The agent loop calls this before every model call.
    pub fn set_step(&self, step: StepInfo) {
        *self
            .step
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = step;
    }

    /// Whether `name` may be offered and called on the current step: no condition, or one that holds.
    #[must_use]
    pub fn is_active(&self, name: &str) -> bool {
        self.conditions.get(name).is_none_or(|condition| {
            let step = self
                .step
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            condition(&step)
        })
    }

    /// How long a call to `name` may run, when the tool says.
    #[must_use]
    pub fn timeout_of(&self, name: &str) -> Option<std::time::Duration> {
        self.get(name)?.timeout()
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&dyn Tool> {
        self.tools
            .iter()
            .find(|t| t.name() == name)
            .map(AsRef::as_ref)
    }

    /// Lets the tools' tunable layer take part: its overlays are applied to the descriptions and to the arguments, and
    /// the mistakes made with the arguments are recorded.
    #[must_use]
    pub fn with_tuning(mut self, tuning: tuning::Tuning) -> Self {
        self.tuning = Some(tuning);
        self
    }

    /// A tool's own description and parameters, before anything of the tunable layer is added.
    #[must_use]
    pub fn base_definition(&self, name: &str) -> Option<ToolDef> {
        let tool = self.get(name)?;
        let found = tool.definition().or_else(|| {
            schemas::definitions()
                .into_iter()
                .chain(simple::definitions())
                .find(|d| d["name"] == name)
        })?;
        let found = economy::gate(found, self.economy.is_on());
        Some(ToolDef {
            name: name.to_owned(),
            description: found["description"].as_str().unwrap_or_default().to_owned(),
            parameters: found["parameters"].clone(),
        })
    }

    /// The arguments as the tool should be asked: the tunable layer's aliases and conversions applied. Judged and
    /// approved as these, so what a person is shown is what runs.
    #[must_use]
    pub fn tuned_arguments(&self, name: &str, args: &Value) -> Value {
        let (Some(tuning), Some(base)) = (&self.tuning, self.base_definition(name)) else {
            return args.clone();
        };
        let mut tuned = tuning.normalize(
            name,
            &base.description,
            &base.parameters,
            &without_why(args),
        );
        // The reason is for the person reading the row, not for the tool: it goes back as it came.
        if let (Some(why), Some(object)) = (args.get(WHY), tuned.as_object_mut()) {
            object.insert(WHY.to_owned(), why.clone());
        }
        tuned
    }

    /// The next step the tunable layer adds to an error about these arguments.
    #[must_use]
    pub fn tuning_hint(&self, name: &str, args: &Value) -> Option<String> {
        let (tuning, base) = (self.tuning.as_ref()?, self.base_definition(name)?);
        tuning.hint(
            name,
            &base.description,
            &base.parameters,
            &without_why(args),
        )
    }

    /// Notes one call of a tool, with the arguments as it was asked and whether they did not fit its schema.
    pub fn note_call(&self, name: &str, args: &Value, invalid: bool) {
        if self.tuning.is_none() {
            return;
        }
        if let Some(base) = self.base_definition(name) {
            tuning::note_call(
                name,
                &base.description,
                &base.parameters,
                &without_why(args),
                invalid,
            );
        }
    }

    /// Reads the connected MCP servers' tools again if any changed.
    pub async fn refresh(&self) {
        mcp::refresh_tools().await;
    }

    /// Run the named tool, or `None` if there is no such tool.
    pub async fn execute(&self, name: &str, args: &Value) -> Option<ToolResult> {
        if self.mcp && name.starts_with("mcp__") && self.get(name).is_none() {
            // A tool of a connected MCP server: its text is the result, its failure an error result.
            if !mcp::definitions()
                .iter()
                .any(|(public, _, _)| public == name)
            {
                return None;
            }
            let result = match mcp::call_public(name, args.clone()).await {
                Ok(content) => ToolResult {
                    content,
                    is_error: false,
                    details: None,
                },
                Err(content) => ToolResult {
                    content,
                    is_error: true,
                    details: None,
                },
            };
            return Some(capped(name, result));
        }
        let tool = self.get(name).filter(|tool| self.is_active(tool.name()))?;
        // Relative paths start from the working directory, wherever the agent has moved it.
        let args = self.workdir.localize(name, args);
        Some(capped(name, tool.execute(&args, &self.cwd).await))
    }

    /// The definitions of the tools in this box, in the order they were added.
    #[must_use]
    pub fn definitions(&self) -> Vec<ToolDef> {
        let originals = schemas::definitions();
        let own = simple::definitions();
        let servers = self
            .mcp
            .then(mcp::definitions)
            .unwrap_or_default()
            .into_iter()
            .map(|(name, description, parameters)| ToolDef {
                name,
                description,
                parameters,
            });
        self.tools
            .iter()
            .filter(|tool| self.is_active(tool.name()))
            .filter_map(|tool| {
                let found = tool.definition().or_else(|| {
                    originals
                        .iter()
                        .chain(own.iter())
                        .find(|d| d["name"] == tool.name())
                        .cloned()
                })?;
                let found = economy::gate(found, self.economy.is_on());
                let mut description = found["description"].as_str().unwrap_or_default().to_owned();
                let mut parameters = found["parameters"].clone();
                if let Some(tuning) = &self.tuning {
                    tuning.apply(tool.name(), &mut description, &mut parameters);
                }
                // Asking to go wider only makes sense while a mode is standing.
                if tool.name() == "shell" && self.confinement.is_confined() {
                    parameters["properties"]["sandbox_permissions"] = serde_json::json!({ "type": "string", "enum": ["workspace-write", "danger-full-access"], "description": "The narrowest wider sandbox mode for a one-shot retry of the exact command the sandbox just denied; the retry asks the user for approval." });
                    parameters["properties"]["justification"] = serde_json::json!({ "type": "string", "description": "Why, in one sentence. Only with sandbox_permissions." });
                }
                with_why(&mut parameters);
                Some(ToolDef {
                    name: tool.name().to_owned(),
                    description,
                    parameters,
                })
            })
            .chain(servers)
            .collect()
    }
}

/// The argument every tool of this box takes besides its own: a few words on why the call is made, shown on its row.
/// It is optional, and a tool never reads it.
pub const WHY: &str = "why";

/// Adds the optional reason to a tool's parameters, unless the tool already has an argument of that name.
fn with_why(parameters: &mut Value) {
    if let Some(properties) = parameters
        .get_mut("properties")
        .and_then(Value::as_object_mut)
    {
        properties.entry(WHY).or_insert_with(|| {
            serde_json::json!({ "type": "string", "description": "Why you make this call, in a few words; shown to the person." })
        });
    }
}

/// The arguments without the reason, for the checks that compare them with what the tool declares.
fn without_why(args: &Value) -> Value {
    let mut args = args.clone();
    if let Some(object) = args.as_object_mut() {
        object.remove(WHY);
    }
    args
}

pub mod host;
pub mod mcp;
pub mod project;
// Where they were before `project/` existed, so callers keep their paths.
pub use project::{dev_server, open_apps};
#[rustfmt::skip]
pub mod proc;
pub mod results;
pub mod skill_tool;
pub mod skills;
pub mod tuning;

#[cfg(test)]
mod why_tests {
    use serde_json::json;

    use super::{WHY, with_why, without_why};

    #[test]
    fn every_tool_may_say_why_and_a_tool_that_has_its_own_why_keeps_it() {
        let mut plain = json!({ "type": "object", "properties": { "path": { "type": "string" } } });
        with_why(&mut plain);
        assert_eq!(plain["properties"][WHY]["type"], "string");
        assert!(plain.get("required").is_none(), "it is never required");

        let mut own = json!({ "type": "object", "properties": { "why": { "type": "number" } } });
        with_why(&mut own);
        assert_eq!(own["properties"][WHY]["type"], "number");

        // A schema with no properties is left as it is.
        let mut none = json!({ "type": "object" });
        with_why(&mut none);
        assert_eq!(none, json!({ "type": "object" }));
    }

    #[test]
    fn the_checks_against_a_schema_do_not_see_the_reason() {
        let args = json!({ "path": "a.txt", "why": "to see the config" });
        assert_eq!(without_why(&args), json!({ "path": "a.txt" }));
        assert_eq!(without_why(&json!("text")), json!("text"));
    }
}
