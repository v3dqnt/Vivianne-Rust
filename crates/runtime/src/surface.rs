//! What every surface that runs the agent (the app, `viv`, the remote server) adds to its toolbox, written once (R1.4):
//! the conversation tools, the schedule tools, and the standing sandbox mode from the settings.

use std::path::Path;
use std::sync::Arc;

use vivianne_tools::Toolbox;
use vivianne_tools::confinement::mode_from_setting;
use vivianne_tools::on_demand::MoreTools;

use crate::config::Resolved;
use crate::orchestration;
use crate::schedule::{store::Store, tools};
use crate::thread_tools::{ListThreads, ReadThread, SearchThreads};

/// Adds the ported session and schedule tools to `toolbox` and sets its file mode. Returns what to warn the person of.
/// Scheduled tasks are delivered by the app while it is open; the other surfaces can still manage them.
#[must_use]
pub fn prepare(toolbox: &mut Toolbox, workspace: &Path, settings: &Resolved) -> Option<String> {
    orchestration::set_spawner(Arc::new(orchestration::StandardSpawner));
    toolbox.add(orchestration::Task);
    toolbox.add(orchestration::TaskOutput);
    toolbox.add(orchestration::WaitTasks);
    toolbox.add(orchestration::CombRead);
    toolbox.add(orchestration::OpenHive);
    toolbox.add(orchestration::KillTask);
    toolbox.add(orchestration::ListSubagentProfiles);
    orchestration::set_max_active(settings.max_active_subagents.value);
    prepare_child(toolbox, workspace, settings);
    let (mode, warning) = mode_from_setting(settings.sandbox.value.as_deref());
    toolbox.confinement().set(mode);
    warning
}

/// [`prepare`] for a subagent's toolbox: everything but the tools that start and collect subagents. The standing
/// sandbox mode is left alone: a subagent's is its parent's, not the setting's.
pub fn prepare_child(toolbox: &mut Toolbox, workspace: &Path, settings: &Resolved) {
    let folder = workspace.display().to_string();
    toolbox.set_shell_timeout(settings.shell_timeout_secs.value as u64);
    toolbox.set_economy(settings.economy_tools.value);
    toolbox.add(ListThreads::new(&folder));
    toolbox.add(ReadThread::new(&folder));
    toolbox.add(SearchThreads::new(&folder));
    let schedules = Store::standard();
    toolbox.add(tools::ScheduleCreate(schedules.clone()));
    toolbox.add(tools::ScheduleList(schedules.clone()));
    toolbox.add(tools::ScheduleView(schedules.clone()));
    toolbox.add(tools::ScheduleEdit(schedules));
    if settings.team.value {
        let boards = orchestration::team::Store::standard();
        for kind in orchestration::team::Kind::ALL {
            toolbox.add(orchestration::team::TeamTool(kind, boards.clone()));
        }
    }
    let groups = toolbox.on_demand().clone();
    groups.set_profile(settings.tool_profile.value);
    toolbox.add(MoreTools(groups));
    toolbox.jobs().keep_output();
}

#[cfg(test)]
#[allow(clippy::doc_markdown)]
mod tests {
    use super::*;

    use std::collections::HashSet;

    /// The snake_case words in `text`: the way a tool or a parameter is named in prose. A name of one word (`read`,
    /// `grep`) cannot be told from English, so it is not checked.
    #[allow(clippy::doc_markdown)]
    fn snake_words(text: &str) -> Vec<String> {
        text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .filter(|w| {
                w.contains('_')
                    && !w.starts_with('_')
                    && !w.ends_with('_')
                    && w.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                    && w.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
            })
            .map(str::to_owned)
            .collect()
    }

    /// The snake_case words of `text` that are neither `known` nor `allowed`.
    fn unknown_names(text: &str, known: &HashSet<String>, allowed: &[&str]) -> Vec<String> {
        snake_words(text)
            .into_iter()
            .filter(|w| !known.contains(w) && !allowed.contains(&w.as_str()))
            .collect()
    }

    #[test]
    fn a_name_that_is_not_there_is_found() {
        let known: HashSet<String> = ["ls", "read_thread"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(
            unknown_names("Use list_dirs or read_thread, then ls.", &known, &[]),
            ["list_dirs"]
        );
        assert!(unknown_names("Use list_dirs.", &known, &["list_dirs"]).is_empty());
    }

    #[test]
    fn no_text_the_model_is_given_names_a_tool_or_parameter_that_is_not_there() {
        let dir = std::env::temp_dir();
        let mut settings = crate::config::resolve_with(
            &dir,
            None,
            &|_| None,
            &serde_json::json!({}),
            &crate::config::ProjectConfig::default(),
        );
        settings.team.value = true;
        let mut toolbox = Toolbox::coding(&dir);
        let _ = prepare(&mut toolbox, &dir, &settings);
        let definitions = toolbox.definitions();
        // What only the app adds (agent_setup): the memory, automation and thread-messaging tools. This list is written by
        // hand and can go stale without this test noticing: when agent_setup adds a tool, add it here.
        let app_only = [
            "remember",
            "recall",
            "reflect",
            "forget",
            "create_automation",
            "list_automations",
            "delete_automation",
            "set_automation_enabled",
            "message_thread",
            "ask_thread",
            "spawn_thread",
        ];
        let mut known: HashSet<String> = definitions.iter().map(|d| d.name.clone()).collect();
        known.extend(app_only.iter().map(|n| (*n).to_owned()));
        for d in &definitions {
            if let Some(properties) = d.parameters["properties"].as_object() {
                known.extend(properties.keys().cloned());
                // The values a parameter takes (an operation or an action) are named in prose too.
                for property in properties.values() {
                    known.extend(
                        property["enum"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|v| v.as_str().map(str::to_owned)),
                    );
                }
            }
        }
        // updated_at is a field of what schedule_view returns, which schedule_edit's description tells the model to pass
        // back. This list cannot catch a parameter that is named wrongly but is a word that exists elsewhere.
        let allowed = [
            "read_only",
            "look_only",
            "workspace_write",
            "danger_full_access",
            "updated_at",
        ];
        // Every text the model is given about tools. The subagent profiles are left out: they can come from the person's own folder.
        let mut texts: Vec<(String, String)> = definitions
            .iter()
            .map(|d| (d.name.clone(), d.description.clone()))
            .collect();
        texts.push((
            "the system prompt".to_owned(),
            crate::prompt::coding_system_prompt(&dir),
        ));
        texts.push((
            "the Plan mode text".to_owned(),
            vivianne_core::Mode::Plan
                .prompt_section()
                .unwrap_or_default()
                .to_owned(),
        ));
        texts.push((
            "the team board text".to_owned(),
            crate::orchestration::team::POLICY.to_owned(),
        ));
        texts.push((
            "the background jobs text".to_owned(),
            vivianne_tools::jobs::GUIDANCE.to_owned(),
        ));
        texts.push((
            "the file reference text".to_owned(),
            vivianne_context::file_ref::FILE_REFERENCE_PROMPT.to_owned(),
        ));
        // A test that checked nothing would pass. These floors are far under today's counts and far over an empty result.
        assert!(
            definitions.len() >= 40,
            "only {} tools were found",
            definitions.len()
        );
        assert!(
            texts
                .iter()
                .all(|(label, text)| !label.is_empty() && !text.trim().is_empty()),
            "an empty text was scanned"
        );
        assert!(
            vivianne_core::Mode::Plan.prompt_section().is_some(),
            "Plan mode has no text to scan"
        );
        let stale: Vec<String> = texts
            .iter()
            .flat_map(|(label, text)| {
                unknown_names(text, &known, &allowed)
                    .into_iter()
                    .map(move |w| format!("{label}: {w}"))
            })
            .collect();
        assert!(stale.is_empty(), "named but not there: {stale:#?}");
    }

    /// Every request carries the tools shown, so they have a budget (a token is about four characters). A new tool goes
    /// into a group of `on_demand`, or takes the place of one that is shown.
    #[test]
    fn the_tools_shown_at_the_start_stay_within_their_budget() {
        let dir = std::env::temp_dir();
        for (profile, budget) in [("lean", 2_000), ("standard", 4_700)] {
            let settings = crate::config::resolve_with(
                &dir,
                None,
                &|_| None,
                &serde_json::json!({ "toolProfile": profile }),
                &crate::config::ProjectConfig::default(),
            );
            let mut toolbox = Toolbox::coding(&dir);
            let _ = prepare(&mut toolbox, &dir, &settings);
            let shown =
                vivianne_tools::on_demand::shown(toolbox.on_demand(), true, toolbox.definitions());
            let bytes: usize = shown
                .iter()
                .map(|d| d.name.len() + d.description.len() + d.parameters.to_string().len())
                .sum();
            let names: Vec<&str> = shown.iter().map(|d| d.name.as_str()).collect();
            println!("{profile}: about {} tokens, {names:?}", bytes / 4);
            assert!(names.contains(&"shell") && names.contains(&"more_tools"));
            assert!(
                bytes / 4 <= budget,
                "{profile}: {} tokens, {names:?}",
                bytes / 4
            );
        }
    }

    #[test]
    fn every_surface_gets_the_same_tools_and_the_configured_mode() {
        let dir = std::env::temp_dir();
        let mut settings = crate::config::resolve_with(
            &dir,
            None,
            &|_| None,
            &serde_json::json!({}),
            &crate::config::ProjectConfig::default(),
        );
        let mut toolbox = Toolbox::coding(&dir);
        assert_eq!(prepare(&mut toolbox, &dir, &settings), None);
        let names: Vec<String> = toolbox.definitions().into_iter().map(|d| d.name).collect();
        for name in [
            "list_threads",
            "read_thread",
            "search_threads",
            "schedule_create",
            "schedule_list",
            "schedule_view",
            "schedule_edit",
            "task",
            "task_output",
            "wait_tasks",
            "kill_task",
            "list_subagent_profiles",
        ] {
            assert_eq!(names.iter().filter(|n| *n == name).count(), 1, "{name}");
        }
        assert!(
            !toolbox.confinement().is_confined(),
            "nothing is confined unless asked"
        );
        let has_board = |t: &Toolbox| t.get("team_task_update").is_some();
        assert!(has_board(&toolbox), "on unless turned off");
        settings.team.value = true;
        let mut team = Toolbox::coding(&dir);
        let _ = prepare(&mut team, &dir, &settings);
        assert!(has_board(&team));
        let mut child = Toolbox::coding(&dir);
        prepare_child(&mut child, &dir, &settings);
        assert!(has_board(&child) && child.get("task").is_none());
        settings.team.value = false;
        settings.sandbox.value = Some("read-only".to_owned());
        let mut confined = Toolbox::coding(&dir);
        let _ = prepare(&mut confined, &dir, &settings);
        assert!(confined.confinement().is_confined());
        let shell = confined
            .definitions()
            .into_iter()
            .find(|d| d.name == "shell")
            .expect("shell");
        assert!(shell.parameters["properties"]["sandbox_permissions"].is_object());
    }
}
