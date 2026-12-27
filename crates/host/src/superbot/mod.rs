//! The Superbot on this computer: the same bot as on the phone, in the app's own chat. It reaches the person's apps,
//! the web and their memory, and hands work over; it has no file, shell or browser tool.
//!
//! Its conversations live in a folder of their own, which is what makes an agent its agent: whatever builds one for
//! that folder (a new thread, another model, a saved one opened) gets this and never the coding agent.

pub mod account_apps;
mod apps;
mod hand;
pub mod known;
mod needs;
pub mod page;
pub(crate) mod policy;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use vivianne_providers::Provider;
use vivianne_runtime::{Agent, ContextSource};
use vivianne_tools::Toolbox;

const NAME: &str = "Superbot";
const PERSONA: &str = "You are the personal assistant of one person, on their computer in Vivianne. You know their \
                       life through your memory, keep an eye on their apps, and give work to their computers.";
const MOST_STEPS: usize = 30;

pub use needs::{NEEDS_PROJECT, NeedsProject};

/// Where the Superbot's conversations are. It holds no files.
#[must_use]
pub fn folder() -> PathBuf {
    let home = vivianne_ai::paths::viv_home().unwrap_or_default();
    home.join("superbot").join("chat")
}

#[must_use]
pub fn is_folder(folder_of_a_thread: &Path) -> bool {
    folder_of_a_thread == folder()
}

/// Whether a folder is the Superbot's own, for its conversations or its work: none of them is a project.
#[must_use]
pub fn owns(folder_of_a_thread: &Path) -> bool {
    is_folder(folder_of_a_thread) || is_job(folder_of_a_thread)
}

/// Where the work the Superbot hands to this computer is done, when it belongs to no project: a folder for each.
#[must_use]
pub fn jobs() -> PathBuf {
    let home = vivianne_ai::paths::viv_home().unwrap_or_default();
    home.join("superbot").join("jobs-superbot")
}

/// Whether a conversation in this folder is such work: shown in the Superbot's section, and in no project.
#[must_use]
pub fn is_job(folder_of_a_thread: &Path) -> bool {
    let jobs = jobs();
    folder_of_a_thread != jobs && folder_of_a_thread.starts_with(jobs)
}

pub(crate) fn agent(provider: Arc<dyn Provider>, model: &str, at: &Path) -> Agent {
    let root = at.display().to_string();
    let policy = Arc::new(policy::Policy::default());
    let mut tools = Toolbox::new(at);
    // Before anything is added: the connected servers of this computer are not the Superbot's.
    tools.without_network();
    vivianne_memory::agent::add_tools(&mut tools, &root);
    apps::add(&mut tools, &policy);
    hand::add(&mut tools, &policy.stash);
    let now = chrono::Local::now().format("It is %A, %Y-%m-%dT%H:%M where they are.");
    let system = vivianne_bots::prompt::attended(NAME, PERSONA, &now.to_string());
    Agent::new(provider, model, Some(system), tools)
        .with_gate(policy)
        .with_max_steps(MOST_STEPS)
        .with_context(ContextSource::new(move || {
            let root = root.clone();
            Box::pin(async move { vivianne_memory::agent::core_block(&root).await })
        }))
}

#[cfg(test)]
mod hand_guard_tests;
#[cfg(test)]
mod hand_tests;
#[cfg(test)]
mod tests;
