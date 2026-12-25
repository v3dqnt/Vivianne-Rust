use super::*;

impl Agent {
    /// The system prompt as sent: the standing instructions, the project's, then the mode's.
    pub(super) fn system_prompt(&self, mode: Mode) -> Option<String> {
        let standing = self
            .context
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let mut sections = Sections::default();
        if let Some(system) = &self.system {
            sections.set("system", order::SYSTEM, system.clone());
        }
        if let Some(standing) = standing {
            sections.set("context", order::CONTEXT, standing);
        }
        // A bot has no mode: nobody approves or reviews as it goes.
        if let (Some(mode), None) = (mode.prompt_section(), &self.unattended) {
            sections.set("mode", order::MODE, mode);
        }
        if self.tools.working_directory().moved() {
            sections.set(
                "working-directory",
                order::CONTEXT + 50,
                format!(
                    "Current working directory: {}. Relative paths and commands start here; the project's folder is {}.",
                    self.tools.working_directory().get().display(),
                    self.tools.working_directory().root().display()
                ),
            );
        }
        let root = self.tools.working_directory().root();
        if vivianne_tools::git::jj::is_jj(&root.to_string_lossy()) {
            sections.set(
                "version-control",
                order::CONTEXT + 45,
                "This repository uses Jujutsu beside Git: commit, branch (bookmarks), rebase and push with `jj`, not `git`.",
            );
        }
        if let Some(policy) = self
            .tools
            .confinement()
            .describe(self.tools.working_directory().root())
        {
            sections.set("sandbox-policy", order::CONTEXT + 40, policy);
        }
        if self.tools.get("read").is_some() {
            // What an `@path` the person typed means.
            sections.set(
                "file-references",
                order::CONTEXT + 44,
                vivianne_context::file_ref::FILE_REFERENCE_PROMPT,
            );
        }
        if self.tools.get("team_task_list").is_some()
            && !(self.tools.get(vivianne_tools::on_demand::NAME).is_some()
                && self.tools.on_demand().hides("team_task_list"))
        {
            sections.set(
                "team",
                order::CONTEXT + 46,
                crate::orchestration::team::POLICY,
            );
        }
        if self.tools.get("job_output").is_some() {
            sections.set(
                "background-jobs",
                order::CONTEXT + 45,
                vivianne_tools::jobs::GUIDANCE,
            );
        }
        // What the caller added or replaced by name wins over the built-in sections.
        sections.merge(&self.sections.lock().unwrap_or_else(PoisonError::into_inner));
        sections.assemble()
    }

    /// Adds a section to the system prompt, or replaces the one of that name (including a built-in one: `system`,
    /// `context`, `mode`). Lower orders come first; see [`order`](crate::sections::order).
    pub fn set_section(&self, name: &str, order: i32, text: impl Into<String>) {
        self.sections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set(name, order, text);
    }

    /// Like [`set_section`](Self::set_section), with text asked for each time the prompt is built.
    pub fn set_dynamic_section(
        &self,
        name: &str,
        order: i32,
        text: impl Fn() -> Option<String> + Send + Sync + 'static,
    ) {
        self.sections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .set_dynamic(name, order, text);
    }

    /// Takes a caller's section back out. A built-in one it replaced comes back.
    pub fn remove_section(&self, name: &str) -> bool {
        self.sections
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(name)
    }

    /// Chooses where the conversation is saved mid-run (`None` stops saving there). See [`Checkpoint`].
    pub fn set_checkpoint(&self, checkpoint: Option<Checkpoint>) {
        *self
            .checkpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = checkpoint;
    }

    /// Saves the conversation now, if a place was chosen. An error stops the run before anything goes out.
    pub(super) fn save_now(&self, history: &[Message]) -> Result<(), AgentError> {
        let place = self
            .checkpoint
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match place {
            Some(save) => (save.0)(history).map_err(AgentError::Checkpoint),
            None => Ok(()),
        }
    }

    pub(super) fn request(
        &self,
        target: &Target,
        history: &[Message],
        thinking: Thinking,
        images: Vec<vivianne_providers::ImagePart>,
    ) -> ChatRequest {
        let mode = self.mode();
        // A bot sees pictures only if the person turned that on.
        let images = if self.unattended().is_some_and(|p| !p.vision) {
            Vec::new()
        } else {
            images
        };
        ChatRequest {
            model: target.model.clone(),
            system: self.system_prompt(mode),
            messages: history.to_vec(),
            tools: self.tool_specs(mode),
            thinking,
            images,
        }
    }
}
