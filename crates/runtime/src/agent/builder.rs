use super::*;

impl Agent {
    #[must_use]
    pub fn new(
        provider: Arc<dyn Provider>,
        model: &str,
        system: Option<String>,
        tools: Toolbox,
    ) -> Self {
        let inbox = Inbox::default();
        let notices = {
            let inbox = Arc::clone(&inbox);
            tools.jobs().on_notice(move |text| {
                inbox
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push_back(text);
            })
        };
        Self {
            targets: vec![Target::new(provider, model)],
            helper: std::sync::Mutex::new(None),
            profile: std::sync::Mutex::new(None),
            chain: Chain::new(1),
            system,
            tools,
            max_steps: DEFAULT_MAX_STEPS,
            retry: RetryPolicy::default(),
            rules: None,
            // A library caller has nobody to ask; an app that has sets `Mode::Ask`.
            mode: Mutex::new(Mode::Auto),
            asking: Mutex::default(),
            gate: None,
            delegated: std::sync::atomic::AtomicBool::new(false),
            asks_all: std::sync::atomic::AtomicBool::new(false),
            held_to: None,
            each_time: Mutex::default(),
            questions: None,
            advisory: None,
            council: None,
            window: AtomicU32::new(0),
            summary_failed_at: AtomicUsize::new(0),
            workspace: None,
            unattended: None,
            hazard: super::hazard::system_one(),
            changes: None,
            edits: None,
            tool_timeout: None,
            result_filter: None,
            sections: Mutex::new(Sections::default()),
            inbox,
            wakes: AtomicU32::new(0),
            woke_with: Mutex::default(),
            thread: Mutex::default(),
            _notices: notices,
            checkpoint: Mutex::new(None),
            context_source: None,
            condensed: None,
            context: Mutex::new(None),
            attachments: None,
            vision: None,
        }
    }

    /// Says which conversation this agent answers. Its subagent and schedule tools work only once it is said.
    pub fn set_thread(&self, thread: &str) {
        *self.thread.lock().unwrap_or_else(PoisonError::into_inner) = Some(thread.to_owned());
    }

    /// Who a tool is told is calling: nothing is changed inside a subagent, which has been told already.
    pub(crate) fn caller(&self) -> Option<crate::orchestration::Caller> {
        if crate::orchestration::caller().is_some() {
            return None;
        }
        let thread = self
            .thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        Some(crate::orchestration::Caller {
            thread,
            mode: self.mode(),
            folder: self.tools.working_directory().root().to_path_buf(),
            model: Some(self.primary()),
            provider: Some(crate::orchestration::ParentProvider(
                self.targets[0].provider.clone(),
            )),
            confinement: self.tools.confinement().clone(),
            team: self.has_team(),
            depth: 0,
            member: None,
        })
    }

    /// Changes what the agent is for: its instructions and the tools it may use.
    pub fn set_mode(&self, mode: Mode) {
        *self.mode.lock().unwrap_or_else(PoisonError::into_inner) = mode;
    }

    /// The provider and model the agent answers with first.
    #[must_use]
    pub fn primary(&self) -> (String, String) {
        let target = &self.targets[0];
        (target.provider.id().to_owned(), target.model.clone())
    }

    /// Sets the model titles and summaries try first, or none.
    pub fn set_helper(&self, helper: Option<Target>) {
        *self.helper.lock().unwrap_or_else(PoisonError::into_inner) = helper;
    }

    /// The models background work asks, in order: the helper, then the chosen model.
    pub(super) fn background_targets(&self) -> Vec<Target> {
        let first = &self.targets[self.chain.order()[0]];
        let helper = self
            .helper
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        helper
            .into_iter()
            .chain(std::iter::once(first.clone()))
            .collect()
    }

    /// Tells the agent how large the model's context window is, so it can condense the conversation before the
    /// window fills. `None` when unknown: it then only condenses after a provider says a request was too large.
    pub fn set_context_window(&self, tokens: Option<u32>) {
        self.window.store(tokens.unwrap_or(0), Ordering::Relaxed);
    }

    /// The conversation this agent answers, once a surface has said.
    pub(crate) fn thread_name(&self) -> Option<String> {
        self.thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn has_tool(&self, name: &str) -> bool {
        self.tools.get(name).is_some()
    }

    pub(crate) fn confinement(&self) -> &vivianne_tools::confinement::Confinement {
        self.tools.confinement()
    }

    pub(crate) fn jobs(&self) -> &vivianne_tools::jobs::Jobs {
        self.tools.jobs()
    }

    /// Lets the agent ask the person questions with the `ask` tool. Without this the tool is not offered, so a run
    /// nobody watches (an automation, a subagent) never waits on a person.
    #[must_use]
    pub fn with_questions(mut self) -> Self {
        let broker = vivianne_interaction::Broker::new();
        self.tools
            .add(vivianne_interaction::AskTool(broker.clone()));
        self.questions = Some(broker);
        self
    }

    /// Turns the advisor on: `consult_advisor` and `present_plan` are offered, and the advisor sees what this agent
    /// sees. `advisor` is only ever a model from `vivianne_core::advisors`; the caller checks that.
    #[must_use]
    pub fn with_advisor(self, advisor: Target) -> Self {
        self.with_advisor_counsel(Arc::new(ProviderCounsel(advisor)))
    }

    /// [`Self::with_advisor`] with any counsel, such as a coding agent over `crate::council::AcpCounsel`.
    #[must_use]
    pub fn with_advisor_counsel(mut self, counsel: Arc<dyn crate::advisor::Counsel>) -> Self {
        let advisory = crate::advisor::Advisory::new(counsel);
        self.tools
            .add(crate::advisor::ConsultAdvisor(advisory.clone()));
        self.tools
            .add(crate::advisor::PresentPlan(advisory.clone()));
        self.advisory = Some(advisory);
        self
    }

    /// Turns on an LLM council in place of the lone advisor: `members`, each already named and built (an API model
    /// over `ProviderCounsel`, a coding agent over `crate::council::AcpCounsel`), review the same finished work at
    /// once through the one `council_review` tool. The caller resolves `vivianne_core::council::Member`s into these
    /// before calling this; the agent only runs what it is given.
    #[must_use]
    pub fn with_council(
        mut self,
        members: Vec<(String, Arc<dyn crate::advisor::Counsel>)>,
    ) -> Self {
        let council = crate::council::Council::new(members);
        self.tools
            .add(crate::council::CouncilReview(council.clone()));
        self.council = Some(council);
        self
    }

    /// The person's answer to an [`AgentEvent::Question`]. `Err` says why it was refused: it did not fit the
    /// questions (the question stays open, so the surface can try again), or it is no longer open.
    pub fn answer_questions(
        &self,
        id: &str,
        answer: vivianne_interaction::Answer,
    ) -> Result<(), String> {
        self.questions
            .as_ref()
            .ok_or_else(|| "this agent asks no questions".to_owned())?
            .answer(id, answer)
    }

    /// Opens the connection to the model's provider ahead of the first request.
    pub async fn warm(&self) {
        if let Some(target) = self.targets.first() {
            target.provider.warm().await;
        }
    }

    /// Limits how long a tool call may run when the tool names no limit of its own.
    #[must_use]
    pub fn with_tool_timeout(mut self, limit: std::time::Duration) -> Self {
        self.tool_timeout = Some(limit);
        self
    }

    /// Changes every tool result after it ran and before the model sees it.
    #[must_use]
    pub fn with_result_filter(mut self, filter: ResultFilter) -> Self {
        self.result_filter = Some(filter);
        self
    }

    /// Holds the agent to `folder`: it asks before anything that reaches outside, and has neither the computer's
    /// connected servers nor helpers that would (`vivianne_core::held`).
    #[must_use]
    pub fn held_to(mut self, folder: std::path::PathBuf) -> Self {
        self.tools.keep_apart(&[
            "task",
            "task_output",
            "wait_tasks",
            "consult_advisor",
            "council_review",
            "message_thread",
            "ask_thread",
            "spawn_thread",
            "run_code",
        ]);
        self.held_to = Some(folder);
        self
    }

    /// The names of every tool this agent has, offered or not.
    #[must_use]
    pub fn tool_names(&self) -> Vec<String> {
        self.tools
            .definitions()
            .into_iter()
            .map(|d| d.name)
            .collect()
    }

    /// Puts `gate` in the place of the mode's rules. Only for an agent whose every tool it knows.
    #[must_use]
    pub fn with_gate(mut self, gate: std::sync::Arc<dyn super::Gate>) -> Self {
        self.gate = Some(gate);
        self
    }

    /// Makes this an agent nobody is watching. `policy` decides the tools in place of the mode: nothing waits for an
    /// answer, the run ends at the first call that needs the person, and project instruction files are not read.
    /// Read [`Unattended::halted`] after the run to see why it ended.
    #[must_use]
    pub fn with_unattended(mut self, policy: Arc<Mutex<Unattended>>) -> Self {
        self.unattended = Some(policy);
        self
    }

    /// The bot's policy, locked.
    pub(super) fn unattended(&self) -> Option<std::sync::MutexGuard<'_, Unattended>> {
        self.unattended
            .as_ref()
            .map(|p| p.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Whether this is a bot that is paused or whose run has ended.
    pub(super) fn bot_stopped(&self) -> bool {
        self.unattended().is_some_and(|mut p| p.stopped())
    }

    /// The tools the model is offered in `mode`.
    pub(super) fn tool_specs(&self, mode: Mode) -> Vec<ToolSpec> {
        if let Some(policy) = self.unattended() {
            return self
                .tools
                .definitions()
                .into_iter()
                .filter(|d| policy.offers(&d.name))
                .map(|d| ToolSpec {
                    name: d.name,
                    description: d.description,
                    parameters: d.parameters,
                })
                .collect();
        }
        if self.gate.is_some() {
            return self
                .tools
                .definitions()
                .into_iter()
                .map(|d| ToolSpec {
                    name: d.name,
                    description: d.description,
                    parameters: d.parameters,
                })
                .collect();
        }
        let profile = *self.profile.lock().unwrap_or_else(PoisonError::into_inner);
        let allowed = self
            .tools
            .definitions()
            .into_iter()
            .filter(|d| mode.allows(&d.name))
            .collect();
        vivianne_tools::on_demand::shown(self.tools.on_demand(), mode == Mode::Auto, allowed)
            .into_iter()
            .filter(|d| profile.is_none_or(|p| !crate::profiler::hides(&p, &d.name)))
            .map(|d| ToolSpec {
                name: d.name,
                description: d.description,
                parameters: d.parameters,
            })
            .collect()
    }

    /// Where the context window goes for `history` under the current mode.
    #[must_use]
    pub fn breakdown(&self, history: &[Message]) -> Breakdown {
        let mode = self.mode();
        let tools: Vec<serde_json::Value> = self
            .tool_specs(mode)
            .into_iter()
            .map(|t| serde_json::json!({ "name": t.name, "description": t.description, "parameters": t.parameters }))
            .collect();
        context::breakdown(
            self.system_prompt(mode).as_deref().unwrap_or_default(),
            &tools,
            history,
        )
    }

    /// Adds the project's instruction files (AGENTS.md, CLAUDE.md, and the user's own in `~/.viv` and `~/.agents`), the
    /// clock and the terminal's place to the conversation as durable messages before each model call. The first folder is
    /// the working directory. An edit to a file lands on the next call, and nothing unchanged is said twice.
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_instructions(mut self, folders: Vec<String>) -> Self {
        if let Some(cwd) = folders.first() {
            self.workspace = Some(WorkspaceContext::new(std::path::Path::new(cwd)));
        }
        self
    }

    /// Keeps every change a run makes in the project's edit history.
    #[must_use]
    pub fn with_edits(mut self, recording: crate::edits::Recording) -> Self {
        self.edits = Some(recording);
        self
    }

    /// Records what each run changes in the working folder: files with their line counts, and each file's comparison.
    #[must_use]
    pub fn with_changes(mut self, recorder: Arc<crate::changes::Recorder>) -> Self {
        self.changes = Some(recorder);
        self
    }

    /// The recorder of this conversation's runs, if one was attached.
    #[must_use]
    pub fn changes(&self) -> Option<&Arc<crate::changes::Recorder>> {
        self.changes.as_ref()
    }

    /// Tells the clock which time zones the client reported for the open turn (a browser's, or the machine's own).
    pub fn report_time_zones(&self, zones: Vec<String>) {
        if let Some(workspace) = &self.workspace {
            workspace.report_zones(zones);
        }
    }

    /// Adds a block of standing context (such as core memory) to the system prompt, asked for at the start of every
    /// run so a change lands on the next message.
    #[must_use]
    pub fn with_context(mut self, source: ContextSource) -> Self {
        self.context_source = Some(source);
        self
    }

    /// Tells `condensed` what leaves the conversation each time its older part is condensed.
    #[must_use]
    pub fn with_condensed(mut self, condensed: crate::Condensed) -> Self {
        self.condensed = Some(condensed);
        self
    }

    /// Lets the agent send what is attached to messages: images as pictures, files as a line naming their copy.
    #[must_use]
    pub fn with_attachments(mut self, store: Arc<vivianne_attachments::Store>) -> Self {
        self.attachments = Some(store);
        self
    }

    /// Says which models take pictures (provider id, model). One that does not gets a line naming the file instead.
    #[must_use]
    pub fn with_vision(mut self, vision: crate::attachments::Vision) -> Self {
        self.vision = Some(vision);
        self
    }

    /// The store attachments are read from, if one is set.
    #[must_use]
    pub fn attachment_store(&self) -> Option<&Arc<vivianne_attachments::Store>> {
        self.attachments.as_ref()
    }

    #[allow(clippy::return_self_not_must_use)]
    pub fn with_max_steps(mut self, max_steps: usize) -> Self {
        self.max_steps = max_steps;
        self
    }

    /// Where to go when the chosen model fails, in order.
    #[must_use]
    pub fn with_fallbacks(mut self, fallbacks: Vec<Target>) -> Self {
        self.targets.extend(fallbacks);
        self.chain = Chain::new(self.targets.len());
        self
    }

    #[must_use]
    pub fn with_retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    /// What to do about each kind of failure: how often to try again, and where to go after. It replaces the retry
    /// policy and the plain walk through the fallbacks.
    #[must_use]
    pub fn with_rules(mut self, rules: Rules) -> Self {
        self.rules = Some(rules);
        self
    }
}
