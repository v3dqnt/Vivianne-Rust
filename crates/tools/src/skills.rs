//! Skills in the Claude Code format, so Vivianne can use the skills and plugins people already have.
//!
//! A skill is a folder with a `SKILL.md` whose front matter (between `---` lines) gives a `name` and a
//! `description`. Plugin roots are searched for any `skills` folder, and a plugin's `commands/<name>.md` files
//! count as skills too. Nothing here reads outside the roots it is given; the caller decides which those are
//! (see [`default_roots`]).

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// One discovered skill or plugin command.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Skill {
    pub name: String,
    pub description: String,
    /// `own`, `project`, `claude`, or the name of the plugin the skill came from.
    pub origin: String,
    /// The `SKILL.md` file (or the plugin command's `.md` file).
    pub path: PathBuf,
    /// The model may load it with the `skill` tool; `disable-model-invocation: true` in the front matter turns this off.
    pub model_invocable: bool,
    /// A person may call it as `/name`; `user-invocable: false` in the front matter turns this off.
    pub user_invocable: bool,
    /// The front matter's `category:`, when the author gave one. `skill_index::category_of` fills in the rest.
    #[serde(default)]
    pub category: Option<String>,
}

/// The folders to search. Each may be absent or missing on disk; that is not an error.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roots {
    /// `~/.viv/skills`.
    pub own: Option<PathBuf>,
    /// `~/.claude/skills`.
    pub claude: Option<PathBuf>,
    /// `<workspace>/.viv/skills` and `<workspace>/.claude/skills`.
    pub project: Vec<PathBuf>,
    /// Other agents' skill folders on this computer, each as `(origin, folder)`, laid out like `~/.claude/skills`.
    pub extra: Vec<(String, PathBuf)>,
    /// Folders searched recursively for plugin skills, e.g. `~/.claude/plugins/cache`.
    pub plugins: Vec<PathBuf>,
}

const MAX_FILE_BYTES: u64 = 256 * 1024;
const MAX_NAME_CHARS: usize = 80;
const MAX_DESCRIPTION_CHARS: usize = 200;
const MAX_PLUGIN_DEPTH: usize = 8;
const MAX_PLUGIN_DIRS: usize = 5000;

/// The order skills are listed in: own, then project, then claude, then plugins.
const RANK_OWN: u8 = 0;
const RANK_PROJECT: u8 = 1;
const RANK_CLAUDE: u8 = 2;
const RANK_EXTRA: u8 = 3;
const RANK_PLUGIN: u8 = 4;

/// Every skill under `roots`, in the order they are listed. A name taken by an earlier skill from the same origin
/// is dropped; one taken by a skill from another origin is kept as `<origin>:<name>`.
#[must_use]
pub fn discover(roots: &Roots) -> Vec<Skill> {
    let mut found: Vec<(u8, Skill)> = Vec::new();
    if let Some(own) = &roots.own {
        scan_flat(own, "own", RANK_OWN, &mut found);
    }
    for root in &roots.project {
        scan_flat(root, "project", RANK_PROJECT, &mut found);
    }
    if let Some(claude) = &roots.claude {
        scan_flat(claude, "claude", RANK_CLAUDE, &mut found);
    }
    for (origin, root) in &roots.extra {
        scan_flat(root, origin, RANK_EXTRA, &mut found);
    }
    for root in &roots.plugins {
        walk_plugins(root, &mut found);
    }
    settle(found)
}

/// The text of a skill without its front matter, capped at 256 KiB.
pub fn read_body(skill: &Skill) -> Result<String, String> {
    let text =
        read_capped(&skill.path).ok_or_else(|| format!("cannot read {}", skill.path.display()))?;
    let (_, body) = split_front_matter(&text);
    Ok(body.trim_start_matches(['\r', '\n']).to_owned())
}

/// The roots of a person's own setup: `~/.viv/skills`, `~/.claude/skills`, the other agents' skill folders and the
/// Claude plugin folders, plus the workspace's `.viv/skills` and `.claude/skills` when there is a workspace. The list
/// is fixed on purpose: a skill's text becomes the agent's instructions, so nothing is found by crawling the disk.
#[must_use]
pub fn default_roots(workspace: Option<&Path>) -> Roots {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from);
    let under = |parts: &[&str]| {
        home.as_ref()
            .map(|h| parts.iter().fold(h.clone(), |path, part| path.join(part)))
    };
    let extra = [
        ("agents", [".agents", "skills"].as_slice()),
        ("codex", &[".codex", "skills"]),
        ("cursor", &[".cursor", "skills"]),
        ("cursor", &[".cursor", "skills-cursor"]),
        ("gemini", &[".gemini", "skills"]),
        ("reasonix", &["AppData", "Roaming", "reasonix", "skills"]),
    ]
    .into_iter()
    .filter_map(|(origin, parts)| Some((origin.to_owned(), under(parts)?)))
    .collect();
    let plugins = [["cache"], ["marketplaces"], ["synced"]]
        .iter()
        .filter_map(|leaf| under(&[".claude", "plugins", leaf[0]]))
        .collect();
    Roots {
        own: crate::host::viv_home().ok().map(|home| home.join("skills")),
        claude: under(&[".claude", "skills"]),
        project: workspace
            .map(|w| {
                vec![
                    w.join(".viv").join("skills"),
                    w.join(".claude").join("skills"),
                ]
            })
            .unwrap_or_default(),
        extra,
        plugins,
    }
}

/// Skills in a root whose folders each hold a `SKILL.md`, one level deep.
fn scan_flat(root: &Path, origin: &str, rank: u8, out: &mut Vec<(u8, Skill)>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        let file = folder.join("SKILL.md");
        // A project's files come from other people: a link in it could name any file of this computer, whose text would
        // then be read out as a skill. The person's own folders may link where they like.
        if rank == RANK_PROJECT && !stays_in_project(root, &file) {
            continue;
        }
        if folder.is_dir() && file.is_file() {
            let folder_name = entry.file_name().to_string_lossy().into_owned();
            if let Some(skill) = load(&file, origin, &folder_name) {
                out.push((rank, skill));
            }
        }
    }
}

/// Whether `file`, under the project's skill folder `root` (`<project>/.claude/skills`), is really in the project.
fn stays_in_project(root: &Path, file: &Path) -> bool {
    let project = root.ancestors().nth(2).unwrap_or(root);
    match (std::fs::canonicalize(project), std::fs::canonicalize(file)) {
        (Ok(project), Ok(file)) => file.starts_with(project),
        _ => false,
    }
}

/// Walks a plugin root for `skills` folders and `commands` folders, without following symlinks.
fn walk_plugins(root: &Path, out: &mut Vec<(u8, Skill)>) {
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut visited = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        if visited >= MAX_PLUGIN_DIRS {
            break;
        }
        visited += 1;
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let entries: Vec<std::fs::DirEntry> = read.flatten().collect();
        let has_dir = |name: &str| {
            entries.iter().any(|e| {
                e.file_name().to_str() == Some(name) && e.file_type().is_ok_and(|t| t.is_dir())
            })
        };
        let is_plugin = has_dir("skills") || has_dir(".claude-plugin");

        for entry in &entries {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if !kind.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if name == "skills" {
                collect_skill_folders(&entry.path(), root, out);
            }
            let skip = name == "node_modules" || name == ".git";
            if !skip && depth < MAX_PLUGIN_DEPTH {
                stack.push((entry.path(), depth + 1));
            }
        }

        if is_plugin && has_dir("commands") {
            collect_commands(&dir.join("commands"), root, out);
        }
    }
}

/// The `<folder>/SKILL.md` skills directly inside a `skills` folder.
fn collect_skill_folders(skills_dir: &Path, plugin_root: &Path, out: &mut Vec<(u8, Skill)>) {
    let Ok(entries) = std::fs::read_dir(skills_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        let file = folder.join("SKILL.md");
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
        if is_dir && file.is_file() {
            let origin = plugin_origin(plugin_root, &file);
            let folder_name = entry.file_name().to_string_lossy().into_owned();
            if let Some(skill) = load(&file, &origin, &folder_name) {
                out.push((RANK_PLUGIN, skill));
            }
        }
    }
}

/// The `<name>.md` files of a plugin's `commands` folder, named `<plugin>:<name>`.
fn collect_commands(commands_dir: &Path, plugin_root: &Path, out: &mut Vec<(u8, Skill)>) {
    let Ok(entries) = std::fs::read_dir(commands_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let is_file = entry.file_type().is_ok_and(|t| t.is_file());
        if !is_file || path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let Some(stem) = path.file_stem().map(|s| s.to_string_lossy().into_owned()) else {
            continue;
        };
        let origin = plugin_origin(plugin_root, &path);
        if let Some(mut skill) = load(&path, &origin, &stem) {
            skill.name = clean_name(&format!("{origin}:{stem}"));
            out.push((RANK_PLUGIN, skill));
        }
    }
}

/// The plugin a file belongs to: the `name` in the nearest `.claude-plugin/plugin.json` above it (inside the plugin
/// root), else the first path component below the root.
fn plugin_origin(plugin_root: &Path, file: &Path) -> String {
    for dir in file.ancestors().skip(1) {
        if !dir.starts_with(plugin_root) || dir == plugin_root {
            break;
        }
        let manifest = dir.join(".claude-plugin").join("plugin.json");
        if let Some(name) = read_capped(&manifest)
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|json| json["name"].as_str().map(clean_name))
            .filter(|name| !name.is_empty())
        {
            return name;
        }
    }
    file.strip_prefix(plugin_root)
        .ok()
        .and_then(|rel| rel.components().next())
        .map_or_else(
            || "plugin".to_owned(),
            |c| c.as_os_str().to_string_lossy().into_owned(),
        )
}

/// Reads one skill file. The name comes from the front matter, or the folder when there is none.
fn load(file: &Path, origin: &str, folder: &str) -> Option<Skill> {
    let text = read_capped(file)?;
    let (fields, body) = parse_front_matter(&text);
    let front_name = field(&fields, "name")
        .map(clean_name)
        .filter(|n| !n.is_empty());
    let name = front_name.unwrap_or_else(|| clean_name(folder));
    let description = match field(&fields, "description") {
        Some(text) => truncate(&single_line(text), MAX_DESCRIPTION_CHARS),
        None => truncate(first_body_line(body), MAX_DESCRIPTION_CHARS),
    };
    Some(Skill {
        name,
        description,
        origin: origin.to_owned(),
        path: file.to_path_buf(),
        model_invocable: !flag(&fields, "disable-model-invocation", false),
        user_invocable: flag(&fields, "user-invocable", true),
        category: field(&fields, "category")
            .map(single_line)
            .filter(|c| !c.is_empty())
            .map(|c| truncate(&c, MAX_NAME_CHARS)),
    })
}

/// Sorts the found skills and applies the duplicate rule. Each name is taken by its first holder; a skill from
/// another origin with the same name is kept under `<origin>:<name>` unless that name is taken too.
pub(crate) fn settle(mut found: Vec<(u8, Skill)>) -> Vec<Skill> {
    found.sort_by(|(ra, a), (rb, b)| (ra, &a.origin, &a.name).cmp(&(rb, &b.origin, &b.name)));
    let mut owner: HashMap<String, (String, String)> = HashMap::new();
    let mut kept = Vec::new();
    for (_, mut skill) in found {
        match owner.get(&skill.name).cloned() {
            None => {
                owner.insert(
                    skill.name.clone(),
                    (skill.origin.clone(), skill.description.clone()),
                );
                kept.push(skill);
            }
            Some((holder, text)) if holder == skill.origin || text == skill.description => {}
            Some(_) => {
                let prefixed = clean_name(&format!("{}:{}", skill.origin, skill.name));
                if owner.contains_key(&prefixed) {
                    continue;
                }
                owner.insert(
                    prefixed.clone(),
                    (skill.origin.clone(), skill.description.clone()),
                );
                skill.name = prefixed;
                kept.push(skill);
            }
        }
    }
    kept
}

/// The file's text, read at most 256 KiB. Invalid UTF-8 is replaced rather than refused.
fn read_capped(file: &Path) -> Option<String> {
    let handle = std::fs::File::open(file).ok()?;
    let mut bytes = Vec::new();
    handle.take(MAX_FILE_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Splits a file into its front matter fields and the body after them. A file without a closed front matter
/// block has no fields and its whole text is the body.
fn parse_front_matter(text: &str) -> (Vec<(String, String)>, &str) {
    let (lines, body) = split_front_matter(text);
    (fields(&lines), body)
}

/// The front matter lines and the body after them. Without a front matter block the lines are empty.
fn split_front_matter(text: &str) -> (Vec<&str>, &str) {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut consumed = 0usize;
    let mut lines = Vec::new();
    let mut parts = text.split_inclusive('\n');
    match parts.next() {
        Some(first) if first.trim_end() == "---" => consumed += first.len(),
        _ => return (Vec::new(), text),
    }
    for part in parts {
        consumed += part.len();
        if part.trim_end() == "---" {
            return (lines, text.get(consumed..).unwrap_or(""));
        }
        lines.push(part.trim_end_matches(['\r', '\n']));
    }
    (Vec::new(), text)
}

/// The top-level `key: value` pairs of the front matter. A value may continue on indented lines, as a block
/// scalar (`>` or `|`) or a multi-line plain or quoted scalar; the pieces are joined with spaces.
fn fields(lines: &[&str]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        i += 1;
        let top_level = !line.starts_with([' ', '\t'])
            && !line.trim().is_empty()
            && !line.trim_start().starts_with('#');
        let Some((key, value)) = line.split_once(':').filter(|_| top_level) else {
            continue;
        };
        let value = value.trim();
        let block = is_block_indicator(value);
        let mut pieces = Vec::new();
        if !block && !value.is_empty() {
            pieces.push(unquote(value));
        }
        while let Some(next) = lines.get(i) {
            if !(next.starts_with([' ', '\t']) || next.trim().is_empty()) {
                break;
            }
            if !next.trim().is_empty() && (block || !value.is_empty()) {
                pieces.push(next.trim());
            }
            i += 1;
        }
        out.push((key.trim().to_owned(), pieces.join(" ")));
    }
    out
}

fn is_block_indicator(value: &str) -> bool {
    value.starts_with(['>', '|'])
        && value[1..]
            .chars()
            .all(|c| matches!(c, '-' | '+' | '0'..='9'))
}

/// A value in matching single or double quotes, without them.
fn unquote(value: &str) -> &str {
    let quoted = value.len() >= 2
        && ((value.starts_with('\'') && value.ends_with('\''))
            || (value.starts_with('"') && value.ends_with('"')));
    if quoted {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// The value of the first non-empty field with this key.
fn field<'a>(fields: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fields
        .iter()
        .find(|(k, v)| k == key && !v.trim().is_empty())
        .map(|(_, v)| v.as_str())
}

/// A true/false front matter value; `default` when it is absent or is neither.
fn flag(fields: &[(String, String)], key: &str, default: bool) -> bool {
    match field(fields, key)
        .map(|v| v.trim().to_lowercase())
        .as_deref()
    {
        Some("true" | "yes") => true,
        Some("false" | "no") => false,
        _ => default,
    }
}

/// A skill name: no control characters, at most 80 characters.
fn clean_name(raw: &str) -> String {
    let visible: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NAME_CHARS)
        .collect();
    visible.trim().to_owned()
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn first_body_line(body: &str) -> &str {
    body.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
}

fn truncate(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

#[cfg(test)]
#[path = "skills_tests.rs"]
mod tests;
