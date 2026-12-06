//! Tools that tune themselves, once per problem. The mistakes callers make with a tool's arguments are recorded by
//! structure (`problems`), a model proposes a small patch to the tool's tunable layer (`overlay`) while the harness is
//! idle, the patch is checked offline (`validate`), and a ledger (`ledger`) makes sure no problem is tuned twice.
//!
//! What stays fixed: what a tool runs, every permission, approval and sandbox check, limits, timeouts, caps, secret
//! masking, and all of this machinery. An overlay is data only, read only from `~/.viv/agent/tool-tuning`, never from a
//! project, and snapshotted when an agent is built so a change reaches new conversations and never alters one in
//! progress (changing a description mid-conversation would break the prompt cache).

pub mod ledger;
pub mod overlay;
pub mod problems;
pub mod validate;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

use self::ledger::{Entry, Ledger, Verdict};
use self::overlay::{Overlay, TUNABLE, base_hash};
use self::problems::{Class, problems, shape};

/// What the optimizer model is told. Compiled in: no project can supply its own.
pub const OPTIMIZER_PROMPT: &str = include_str!("optimizer.md");

#[must_use]
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Where everything is kept.
#[must_use]
pub fn dir() -> Option<PathBuf> {
    crate::host::viv_home()
        .ok()
        .map(|home| home.join("agent").join("tool-tuning"))
}

fn overlay_file(tool: &str) -> Option<PathBuf> {
    Some(dir()?.join("overlays").join(format!("{tool}.json")))
}

fn history_file(tool: &str, version: u32) -> Option<PathBuf> {
    Some(
        dir()?
            .join("history")
            .join(format!("{tool}.{version}.json")),
    )
}

fn ledger_file() -> Option<PathBuf> {
    Some(dir()?.join("ledger.json"))
}

static LEDGER: Mutex<()> = Mutex::new(());

/// Reads the ledger, lets `change` alter it, and writes it back, whole. `None` when the ledger cannot be read (it is
/// left as it is, and nothing is recorded or tuned until it is fixed) or written.
pub fn with_ledger<R>(change: impl FnOnce(&mut Ledger) -> R) -> Option<R> {
    let file = ledger_file()?;
    let _held = LEDGER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut ledger = ledger::load(&file).ok()?;
    let out = change(&mut ledger);
    ledger::save(&file, &ledger).ok()?;
    Some(out)
}

/// The overlay in use for `tool`, if one is saved and readable.
#[must_use]
pub fn current(tool: &str) -> Option<Overlay> {
    let text = std::fs::read_to_string(overlay_file(tool)?).ok()?;
    serde_json::from_str(&text)
        .ok()
        .filter(|o: &Overlay| o.tool == tool && TUNABLE.contains(&tool))
}

fn save(overlay: &Overlay) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(overlay).map_err(|e| e.to_string())?;
    for file in [
        overlay_file(&overlay.tool),
        history_file(&overlay.tool, overlay.version),
    ]
    .into_iter()
    .flatten()
    {
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        crate::files::guard::write_atomic_blocking(&file, &text).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Puts back the overlay before the one in use, or removes the overlay if there was none before.
pub fn revert(tool: &str) {
    let Some(now) = current(tool) else { return };
    let before = (1..now.version).rev().find_map(|version| {
        let text = std::fs::read_to_string(history_file(tool, version)?).ok()?;
        serde_json::from_str::<Overlay>(&text).ok()
    });
    match (before, overlay_file(tool)) {
        (Some(before), _) => {
            // Kept as a new version, so the history only ever grows and a later revert goes one step further back.
            let _ = save(&Overlay {
                version: now.version + 1,
                ..before
            });
        }
        (None, Some(file)) => {
            let _ = std::fs::remove_file(file);
        }
        _ => {}
    }
}

/// The overlays as they are now, taken once when an agent is built.
#[derive(Debug, Clone, Default)]
pub struct Tuning {
    overlays: HashMap<String, Overlay>,
}

impl Tuning {
    #[must_use]
    pub fn load() -> Self {
        Self {
            overlays: TUNABLE
                .iter()
                .filter_map(|tool| current(tool).map(|o| ((*tool).to_owned(), o)))
                .collect(),
        }
    }

    /// The overlay for `tool` if it was written for this very definition.
    fn fit(&self, tool: &str, description: &str, parameters: &Value) -> Option<&Overlay> {
        self.overlays
            .get(tool)
            .filter(|o| o.base == base_hash(description, parameters))
    }

    /// The tool as the model should read it.
    pub fn apply(&self, tool: &str, description: &mut String, parameters: &mut Value) {
        if let Some(overlay) = self.fit(tool, description, parameters) {
            let overlay = overlay.clone();
            overlay.apply(description, parameters);
        }
    }

    /// The call's arguments with the tool's aliases and conversions applied, as the tool should be asked.
    #[must_use]
    pub fn normalize(
        &self,
        tool: &str,
        description: &str,
        parameters: &Value,
        args: &Value,
    ) -> Value {
        match self.fit(tool, description, parameters) {
            Some(overlay) => overlay.normalize(parameters, args),
            None => args.clone(),
        }
    }

    /// The next step the overlay adds to an error about these arguments, if it has one.
    #[must_use]
    pub fn hint(
        &self,
        tool: &str,
        description: &str,
        parameters: &Value,
        args: &Value,
    ) -> Option<String> {
        let overlay = self.fit(tool, description, parameters)?;
        let problem = problems(parameters, args).into_iter().next()?;
        overlay.hint(problem.class).map(str::to_owned)
    }
}

/// Notes one call of a tunable tool. `args` are the arguments as the tool was asked, and `invalid` whether they did not
/// fit its schema. A mistake is noted, and a patch that is judged is settled; a regression puts the tool's previous
/// overlay back. Does nothing for a tool that may not be tuned.
pub fn note_call(tool: &str, description: &str, parameters: &Value, args: &Value, invalid: bool) {
    if !TUNABLE.contains(&tool) {
        return;
    }
    let found = if invalid {
        problems(parameters, args)
    } else {
        Vec::new()
    };
    let shape = shape(args);
    let at = now();
    let base = json!({ "description": description, "parameters": parameters });
    let verdicts = with_ledger(|ledger| {
        ledger.count_call(tool);
        ledger.keep_base(tool, &base);
        let mut verdicts: Vec<Verdict> = found
            .iter()
            .filter_map(|problem| ledger.note(tool, problem, shape.clone(), at))
            .collect();
        verdicts.extend(ledger.settle(at));
        verdicts
    });
    for verdict in verdicts.into_iter().flatten() {
        if let Verdict::Revert { tool, .. } = verdict {
            revert(&tool);
        }
    }
}

/// The mistakes ready for a patch, with what the model is shown of each.
#[derive(Debug, Clone)]
pub struct Batch {
    pub tool: String,
    /// The tool's description and parameters as the agent saw them.
    pub description: String,
    pub parameters: Value,
    pub entries: Vec<(String, Entry)>,
}

/// The next tool with mistakes worth a patch, if any. Nothing open means nothing to do.
#[must_use]
pub fn pending() -> Option<Batch> {
    let at = now();
    with_ledger(|ledger| {
        let (tool, ids) = ledger.due(at)?;
        let entries = ids
            .into_iter()
            .filter_map(|id| ledger.signatures.get(&id).cloned().map(|e| (id, e)))
            .collect();
        let base = ledger.tools.get(&tool).and_then(|t| t.base.clone())?;
        let description = base["description"].as_str()?.to_owned();
        Some(Batch {
            tool,
            description,
            parameters: base["parameters"].clone(),
            entries,
        })
    })
    .flatten()
}

/// Checks the model's reply for `batch` and, if it passes, puts it in use and starts its watch. The reasons for a
/// refusal are returned, and the batch is marked refused so it rests.
///
/// # Errors
/// Why nothing was changed.
pub fn adopt(
    batch: &Batch,
    reply_text: &str,
    description: &str,
    parameters: &Value,
) -> Result<u32, String> {
    let ids: Vec<String> = batch.entries.iter().map(|(id, _)| id.clone()).collect();
    let refuse = |why: String| {
        let at = now();
        let _ = with_ledger(|ledger| ledger.refused(&ids, at));
        Err(why)
    };
    let reply = match validate::parse(reply_text) {
        Ok(reply) if reply.tool == batch.tool => reply,
        Ok(_) => return refuse("the reply is for another tool".to_owned()),
        Err(why) => return refuse(why),
    };
    if reply.patch.description.is_none() && reply.signatures.is_empty() {
        return Ok(0);
    }
    let entries: Vec<&Entry> = batch.entries.iter().map(|(_, e)| e).collect();
    let hash = base_hash(description, parameters);
    let previous = current(&batch.tool);
    let mut next = match validate::check(&reply, previous.as_ref(), &hash, parameters, &entries) {
        Ok(next) => next,
        Err(why) => return refuse(why),
    };
    next.version = previous.as_ref().map_or(0, |o| o.version) + 1;
    if let Err(why) = save(&next) {
        return refuse(why);
    }
    let answered = reply.signatures;
    let (at, version) = (now(), next.version);
    let _ = with_ledger(|ledger| ledger.patched(&batch.tool, &answered, version, at));
    Ok(version)
}

/// The tools that have an overlay in use, with its version.
#[must_use]
pub fn changes() -> Vec<(String, u32)> {
    TUNABLE
        .iter()
        .filter_map(|tool| current(tool).map(|o| ((*tool).to_owned(), o.version)))
        .collect()
}

/// A person put a tool's earlier text back: the overlay goes, and the ledger stops watching it or counting it fixed.
pub fn revert_by_person(tool: &str) {
    revert(tool);
    let at = now();
    let _ = with_ledger(|ledger| ledger.rejected_by_person(tool, at));
}

/// Lets a batch rest without a model's answer (its tool could not be shown to the model).
pub fn rest(batch: &Batch) {
    let ids: Vec<String> = batch.entries.iter().map(|(id, _)| id.clone()).collect();
    let at = now();
    let _ = with_ledger(|ledger| ledger.refused(&ids, at));
}

/// The class names, for the model's prompt.
#[must_use]
pub fn classes() -> [&'static str; 3] {
    [
        Class::UnknownParam.name(),
        Class::MissingArg.name(),
        Class::WrongType.name(),
    ]
}
