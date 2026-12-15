//! The `skill` tool: the agent finds an instruction folder by what it is for, then loads it by name. Skills come from
//! `skills.rs` (Vivianne's own, the project's, Claude Code's and its plugins'); the ones the person has switched off in
//! Settings are not offered. Nothing is listed up front, so any number of skills costs no context until one is wanted.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde_json::{Value, json};

use crate::builtin::{Tool, ToolResult};
use crate::skills::{self, Skill};

/// At most this many matches are listed.
const LISTED: usize = 12;

/// The file that holds the names switched off, under `~/.viv/agent`.
fn off_file() -> Option<PathBuf> {
    crate::host::viv_home()
        .ok()
        .map(|home| home.join("agent").join("skills-off.json"))
}

/// The names of the skills the person switched off.
#[must_use]
pub fn switched_off() -> BTreeSet<String> {
    off_file()
        .and_then(|file| read_off(&file))
        .unwrap_or_default()
}

fn read_off(file: &Path) -> Option<BTreeSet<String>> {
    serde_json::from_str(&std::fs::read_to_string(file).ok()?).ok()
}

/// Switches a skill on or off for every thread.
///
/// # Errors
/// The list could not be written.
pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    let file = off_file().ok_or("No home folder for Vivianne.")?;
    write_off(&file, name, on)
}

fn write_off(file: &Path, name: &str, on: bool) -> Result<(), String> {
    let mut off = read_off(file).unwrap_or_default();
    if on {
        off.remove(name)
    } else {
        off.insert(name.to_owned())
    };
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    }
    std::fs::write(
        file,
        serde_json::to_string(&off).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())
}

/// The skills whose name or description holds every word of `query`, best first: a name that starts with the query
/// comes before one that merely contains it, and that before a match in the description.
#[must_use]
pub fn matching<'a>(skills: &'a [Skill], query: &str) -> Vec<&'a Skill> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut found: Vec<(u8, &Skill)> = skills
        .iter()
        .filter_map(|skill| {
            let name = skill.name.to_lowercase();
            let text = format!("{name} {}", skill.description.to_lowercase());
            if !words.iter().all(|word| text.contains(word.as_str())) {
                return None;
            }
            let rank = if words
                .first()
                .is_some_and(|word| name.starts_with(word.as_str()))
            {
                0
            } else if words.iter().all(|word| name.contains(word.as_str())) {
                1
            } else {
                2
            };
            Some((rank, skill))
        })
        .collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, skill)| skill).collect()
}

/// What loading a skill returns: its instructions, with the folder named so relative files can be found.
#[must_use]
pub fn rendered(skill: &Skill, body: &str) -> String {
    let folder = skill
        .path
        .parent()
        .map(|dir| dir.display().to_string())
        .unwrap_or_default();
    format!(
        "<skill_content name=\"{}\">
<skill_resources>
Files the instructions mention are relative to this folder: {folder}
</skill_resources>
<skill_instructions>
{}
</skill_instructions>
</skill_content>",
        skill.name,
        body.trim()
    )
}

/// A person's `/name rest` turned into the skill's instructions followed by `rest`, when `name` is a skill they may
/// call. `None` when the text is not that, so it is sent as typed. Only text a person typed goes through here.
#[must_use]
pub fn expand_slash(text: &str, workspace: &Path) -> Option<String> {
    let typed = text.trim_start().strip_prefix('/')?;
    let (name, rest) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
    if name.is_empty() {
        return None;
    }
    let skill = skills::discover(&skills::default_roots(Some(workspace)))
        .into_iter()
        .find(|skill| skill.user_invocable && skill.name == name)?;
    let body = skills::read_body(&skill).ok()?;
    let rest = rest.trim();
    Some(if rest.is_empty() {
        rendered(&skill, &body)
    } else {
        format!(
            "{}

{rest}",
            rendered(&skill, &body)
        )
    })
}

#[allow(missing_debug_implementations)]
pub struct SkillTool {
    root: PathBuf,
}

impl SkillTool {
    #[must_use]
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    fn offered(&self) -> Vec<Skill> {
        let off = switched_off();
        skills::discover(&skills::default_roots(Some(&self.root)))
            .into_iter()
            .filter(|skill| skill.model_invocable && !off.contains(&skill.name))
            .collect()
    }
}

#[async_trait]
impl Tool for SkillTool {
    #[allow(clippy::unnecessary_literal_bound)]
    fn name(&self) -> &str {
        "skill"
    }

    fn definition(&self) -> Option<Value> {
        Some(json!({
            "name": "skill",
            "description": "Instruction folders for particular kinds of work (Vivianne's own, the project's, and those of Claude Code and its plugins). `query` lists the ones that fit what you are about to do; `name` loads one and returns its instructions to follow. Look before starting work a skill might cover.",
            "parameters": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "What you are about to do, in a few words" },
                    "name": { "type": "string", "description": "The exact name of the skill to load" }
                }
            }
        }))
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let (name, query) = (
            args["name"].as_str().unwrap_or("").trim().to_owned(),
            args["query"].as_str().unwrap_or("").trim().to_owned(),
        );
        let tool = Self {
            root: self.root.clone(),
        };
        let done = tokio::task::spawn_blocking(move || {
            let all = tool.offered();
            if !name.is_empty() {
                let Some(skill) = all.iter().find(|skill| skill.name == name) else {
                    let near: Vec<String> = matching(&all, &name)
                        .into_iter()
                        .take(5)
                        .map(|skill| skill.name.clone())
                        .collect();
                    return Err(format!(
                        "No skill named '{name}'.{}",
                        if near.is_empty() {
                            String::new()
                        } else {
                            format!(" Close: {}.", near.join(", "))
                        }
                    ));
                };
                let body = skills::read_body(skill)?;
                return Ok(format!(
                    "Skill {} (folder: {})\n\n{body}",
                    skill.name,
                    skill
                        .path
                        .parent()
                        .map(|dir| dir.display().to_string())
                        .unwrap_or_default()
                ));
            }
            let found: Vec<&Skill> = if query.is_empty() {
                all.iter().collect()
            } else {
                matching(&all, &query)
            };
            if found.is_empty() {
                return Ok(format!(
                    "No skill fits '{query}'. {} skills are installed; try other words.",
                    all.len()
                ));
            }
            let lines: Vec<String> = found
                .iter()
                .take(LISTED)
                .map(|skill| format!("- {}: {}", skill.name, skill.description))
                .collect();
            let more = found.len().saturating_sub(LISTED);
            Ok(format!(
                "{}{}",
                lines.join("\n"),
                if more > 0 {
                    format!("\n(and {more} more: narrow the query)")
                } else {
                    String::new()
                }
            ))
        })
        .await;
        match done {
            Ok(Ok(text)) => ToolResult::ok(text),
            Ok(Err(why)) => ToolResult::failure(why),
            Err(error) => ToolResult::failure(error.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, description: &str) -> Skill {
        Skill {
            name: name.into(),
            description: description.into(),
            origin: "own".into(),
            path: PathBuf::from(name),
            model_invocable: true,
            user_invocable: true,
        }
    }

    #[test]
    #[allow(clippy::needless_borrows_for_generic_args)]
    fn a_typed_slash_name_loads_a_skill_a_person_may_call() {
        let scratch =
            std::env::temp_dir().join(format!("viv-slash-{}", uuid::Uuid::new_v4().simple()));
        let folder = &scratch.join(".viv").join("skills").join("greet");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            "---
name: greet
description: say hi
---
Say hi warmly.",
        )
        .unwrap();
        let hidden = &scratch.join(".viv").join("skills").join("quiet");
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(
            hidden.join("SKILL.md"),
            "---
name: quiet
user-invocable: false
---
Shh.",
        )
        .unwrap();
        let sent = expand_slash("/greet to Sam", &scratch).unwrap();
        assert!(
            sent.starts_with("<skill_content name=\"greet\">")
                && sent.contains("Say hi warmly.")
                && sent.ends_with("to Sam")
        );
        assert!(expand_slash("/quiet", &scratch).is_none());
        assert!(expand_slash("/nothing", &scratch).is_none());
        assert!(expand_slash("hello", &scratch).is_none());
        let _ = std::fs::remove_dir_all(&scratch);
    }

    #[test]
    fn matches_are_ranked_by_where_the_words_are() {
        let all = [
            skill("deploy-checklist", "before shipping"),
            skill("review", "check a deploy"),
            skill("deploy", "ship it"),
            skill("other", "nothing"),
        ];
        let names: Vec<&str> = matching(&all, "deploy")
            .into_iter()
            .map(|skill| skill.name.as_str())
            .collect();
        assert_eq!(names, ["deploy-checklist", "deploy", "review"]);
        assert!(matching(&all, "zzz").is_empty());
        assert_eq!(matching(&all, "check deploy").len(), 2);
    }

    #[test]
    fn the_names_switched_off_are_kept_in_a_file() {
        let dir = std::env::temp_dir().join(format!("viv-skills-off-{}", std::process::id()));
        let file = dir.join("agent").join("skills-off.json");
        assert_eq!(read_off(&file), None);
        write_off(&file, "a", false).unwrap();
        write_off(&file, "b", false).unwrap();
        write_off(&file, "a", true).unwrap();
        assert_eq!(
            read_off(&file).unwrap().into_iter().collect::<Vec<_>>(),
            ["b"]
        );
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(dir.join("agent")).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }
}
