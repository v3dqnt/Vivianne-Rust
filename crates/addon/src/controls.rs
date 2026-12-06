//! The rest of a conversation's calls: what it is set to, its model, commands, workflows, undo and notifications.

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_core::Thinking;

use crate::chat::{ChatHandle, Suggest, failed, json, word};
use crate::job::Job;

#[napi]
impl ChatHandle {
    /// Fills the chat from a saved thread.
    #[napi(catch_unwind)]
    pub fn open(&self, thread: String) -> Result<()> {
        self.chat.open(&thread).map_err(failed)
    }

    /// A coding agent's own models, as `{label, current, models}`; `null` for Vivianne's own agent. Reads the disk.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn agent_models(&self) -> AsyncTask<Job> {
        let chat = self.chat.clone();
        Job::task(move || json(&chat.agent_models()))
    }

    #[napi(catch_unwind)]
    pub fn set_agent_model(&self, id: String) {
        self.chat.set_agent_model(&id);
    }

    /// `{mode, sandbox, team}`.
    #[napi(catch_unwind)]
    pub fn controls(&self) -> Result<String> {
        json(&self.chat.controls())
    }

    #[napi(catch_unwind)]
    pub fn set_mode(&self, mode: String) -> Result<()> {
        self.chat.set_mode(word(mode)?);
        Ok(())
    }

    #[napi(catch_unwind)]
    pub fn set_sandbox(&self, mode: String) -> Result<()> {
        self.chat.set_sandbox_named(&mode).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn set_team(&self, on: bool) {
        self.chat.set_team(on);
    }

    #[napi(catch_unwind)]
    pub fn team_off_needs_ok(&self) -> bool {
        self.chat.team_off_needs_ok()
    }

    #[napi(catch_unwind)]
    pub fn plan_ready(&self) -> bool {
        self.chat.plan_ready()
    }

    #[napi(catch_unwind)]
    pub fn leave_plan(&self) {
        self.chat.leave_plan();
    }

    #[napi(catch_unwind)]
    pub fn approve_plan(&self, thinking: String) -> Result<()> {
        self.chat.approve_plan(word::<Thinking>(thinking)?);
        Ok(())
    }

    /// Asks the providers what they offer; the list is in `models` once it resolves.
    #[napi(catch_unwind)]
    pub fn look_up_models(&self) -> Result<()> {
        let chat = self.chat.clone();
        crate::runtime()?
            .spawn(async move { chat.set_models(vivianne_host::chat::models::discover().await) });
        Ok(())
    }

    #[napi(catch_unwind)]
    pub fn models(&self) -> Result<String> {
        json(&self.chat.models())
    }

    #[napi(catch_unwind)]
    pub fn select_model(&self, provider: String, id: String) {
        self.chat.select_model(&provider, &id);
    }

    /// What to offer for the `@` or `/` ending at `cursor`.
    #[napi(catch_unwind, ts_return_type = "Promise<string>")]
    pub fn suggest(&self, text: String, cursor: u32) -> AsyncTask<Suggest> {
        AsyncTask::new(Suggest::new(self.chat.clone(), text, cursor))
    }

    /// Does the named command; what is left for the interface comes back, or `null`.
    #[napi(catch_unwind)]
    pub fn command(&self, name: String) -> Result<String> {
        json(&self.chat.command(&name))
    }

    /// `steps` as JSON: `[{prompt, askFirst}]`.
    #[napi(catch_unwind)]
    pub fn run_automation(
        &self,
        name: String,
        prompt: String,
        steps: String,
        thinking: String,
    ) -> Result<()> {
        let steps: Vec<vivianne_host::chat::controller::Step> =
            serde_json::from_str(&steps).map_err(failed)?;
        self.chat
            .run_automation(&name, &prompt, steps, word(thinking)?);
        Ok(())
    }

    #[napi(catch_unwind)]
    pub fn run_scheduled(
        &self,
        name: String,
        message: String,
        new: bool,
        thinking: String,
    ) -> Result<()> {
        self.chat
            .run_scheduled(&name, &message, new, word(thinking)?);
        Ok(())
    }

    #[napi(catch_unwind)]
    pub fn offer_resume(&self) {
        self.chat.offer_resume();
    }

    #[napi(catch_unwind)]
    pub fn undo_last_run(&self) {
        self.chat.undo_last_run();
    }

    #[napi(catch_unwind)]
    pub fn rewind(&self, index: u32) {
        self.chat.rewind(index as usize);
    }

    #[napi(catch_unwind)]
    pub fn message_text(&self, index: u32) -> Option<String> {
        self.chat.message_text(index as usize)
    }

    #[napi(catch_unwind)]
    pub fn refresh_figures(&self) {
        self.chat.refresh_figures();
    }

    #[napi(catch_unwind)]
    pub fn set_focused(&self, focused: bool) {
        self.chat.set_focused(focused);
    }
}
