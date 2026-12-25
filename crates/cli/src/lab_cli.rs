//! `viv lab`: runs the task suite in `lab/` against the agent as it is built now, and compares two runs.
//!
//! - `viv lab eval [--split S] [--task ID]... [--trials N] [--lab DIR] [--json]`: every task of the split (dev by
//!   default) `N` times (3 by default), each in a fresh copy of its workspace, then its check. Trials go to
//!   `lab/runs/<run>/trials.jsonl`, each trial's raw trace to `lab/runs/<run>/traces/`, and one line to
//!   `lab/results.tsv`.
//! - `viv lab compare <candidate> <incumbent> [--margin M] [--lab DIR] [--json]`: both runs rescored from their
//!   trials under today's weights, on the tasks both scored, and whether the candidate clears the margin.
//!
//! The scoring rules are `vivianne_lab::score`; the suite's layout is `vivianne_lab::suite`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::sync::mpsc::unbounded_channel;
use vivianne_core::{Message, Mode, Role, Thinking};
use vivianne_lab::score::{self, Outcome, Raw, Trial, Weights};
use vivianne_lab::suite::{self, Split, Task};
use vivianne_providers::env;
use vivianne_runtime::{Agent, AgentEvent, coding_system_prompt};
use vivianne_tools::Toolbox;

use crate::lab_loop;
use crate::take_flag;

pub async fn lab(mut args: Vec<String>) -> Result<(), String> {
    let json = take_switch(&mut args, "--json");
    let lab = PathBuf::from(take_flag(&mut args, "--lab").unwrap_or_else(|| "lab".to_owned()));
    // Absolute, so `{task}` in a check still names the task's folder from inside the trial's copy.
    let lab = std::path::absolute(&lab).map_err(|e| format!("{}: {e}", lab.display()))?;
    match args.first().map(String::as_str) {
        Some("eval") => eval(&lab, args[1..].to_vec(), json).await,
        Some("compare") => compare(&lab, args[1..].to_vec(), json),
        Some("profile") => lab_loop::profile(&args[1..]),
        Some("audit") => lab_loop::audit_file(&lab, &args[1..]),
        Some("propose") => lab_loop::propose(&lab, args[1..].to_vec()).await,
        Some("observe") => {
            crate::lab_observe::observe(&vivianne_ai::paths::viv_home_path(&["agent", "threads"]))
        }
        Some("next") => lab_loop::next(&lab, args[1..].to_vec()),
        _ => usage("usage: viv lab eval|compare|profile|audit|next (see docs/cli-shape.md)"),
    }
}

/// A usage error: said on standard error, exit 2 (R5.2).
fn usage(why: &str) -> ! {
    eprintln!("viv: {why}");
    std::process::exit(2);
}

fn take_switch(args: &mut Vec<String>, flag: &str) -> bool {
    let had = args.iter().any(|a| a == flag);
    args.retain(|a| a != flag);
    had
}

async fn eval(lab: &Path, mut args: Vec<String>, json: bool) -> Result<(), String> {
    let split = match take_flag(&mut args, "--split") {
        Some(name) => {
            Split::parse(&name).unwrap_or_else(|| usage(&format!("no split named {name}")))
        }
        None => Split::Dev,
    };
    let trials: u32 = take_flag(&mut args, "--trials")
        .map_or(Ok(3), |n| n.parse())
        .unwrap_or_else(|_| usage("--trials takes a number"));
    // A candidate harness, named by file, and the run it was built on.
    let candidate = take_flag(&mut args, "--harness");
    let parent = take_flag(&mut args, "--parent");
    let again = take_switch(&mut args, "--again");
    let mut wanted = Vec::new();
    while let Some(id) = take_flag(&mut args, "--task") {
        wanted.push(id);
    }
    if let Some(extra) = args.first() {
        usage(&format!("unexpected argument {extra}"));
    }
    let tasks: Vec<Task> = suite::load(lab, Some(split))?
        .into_iter()
        .filter(|task| wanted.is_empty() || wanted.contains(&task.id))
        .collect();
    if tasks.is_empty() {
        return Err(format!(
            "no {} tasks to run in {}",
            split.name(),
            lab.display()
        ));
    }
    if let Some(file) = &candidate {
        let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        let harness = vivianne_lab::Harness::from_json(&text)?;
        // The same numbers as a harness already run on this split would only spend tokens to measure noise.
        if !again
            && vivianne_lab::archive::is_repeat(
                harness.version(),
                &lab_loop::seen_versions(lab, split),
            )
        {
            usage(&format!(
                "harness {:016x} was already run on {}; pass --again to run it anyway",
                harness.version(),
                split.name()
            ));
        }
        vivianne_lab::install(harness)?;
    }
    let version = vivianne_lab::harness().version();
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let run = format!("{started}-{version:016x}");
    let dir = lab.join("runs").join(&run);
    std::fs::create_dir_all(dir.join("traces")).map_err(|e| e.to_string())?;
    lab_loop::write_meta(
        &dir,
        version,
        split,
        parent.as_deref(),
        candidate.as_deref(),
    )?;
    let mut done = Vec::new();
    for task in &tasks {
        for index in 0..trials {
            let mut trial = one_trial(task, index, &dir).await;
            // An infrastructure failure gets one more try; a second one leaves the task out of the averages.
            if matches!(trial.outcome, Outcome::Invalid { .. }) {
                trial = one_trial(task, index, &dir).await;
            }
            eprintln!("{} #{}: {}", task.id, index + 1, describe(&trial.outcome));
            append(
                &dir.join("trials.jsonl"),
                &serde_json::to_string(&trial).map_err(|e| e.to_string())?,
            )?;
            done.push(trial);
        }
    }
    let raw = Raw::of(&done, None);
    let weights = Weights::default();
    let noise = score::noise(&done);
    record_result(lab, &run, split, tasks.len(), trials, &raw, weights, noise)?;
    if json {
        let report = serde_json::json!({
            "run": run, "harness": format!("{version:016x}"), "split": split.name(), "raw": raw,
            "score": raw.score(weights), "noise": noise,
        });
        println!("{report}");
    } else {
        println!(
            "run {run}: score {:.4} (criteria {:.1}%, all-pass {:.1}%, {:.0} tokens a trial), {} valid, {} invalid, noise {}",
            raw.score(weights),
            raw.criterion_rate * 100.0,
            raw.all_pass_rate * 100.0,
            raw.tokens_per_trial,
            raw.valid,
            raw.invalid,
            noise.map_or_else(|| "unmeasured".to_owned(), |n| format!("{n:.4}")),
        );
    }
    Ok(())
}

fn describe(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Scored {
            passed,
            total,
            tokens,
        } => format!("{passed}/{total} criteria, {tokens} tokens"),
        Outcome::Invalid { reason } => format!("invalid ({reason})"),
    }
}

/// One trial: a fresh copy of the workspace, the agent on the request until it stops or the time runs out, then the
/// check. Its raw trace (the conversation and the check's output) is kept beside the run.
async fn one_trial(task: &Task, index: u32, run: &Path) -> Trial {
    // A neutral name: the folder's name reaches the agent's prompt, and a task id there would tell it the task.
    let scratch = std::env::temp_dir()
        .join("viv-lab")
        .join(uuid::Uuid::new_v4().simple().to_string());
    let place = scratch.join("project");
    let outcome = match attempt(task, &place, run, index).await {
        Ok(outcome) => outcome,
        Err(reason) => Outcome::Invalid { reason },
    };
    let _ = std::fs::remove_dir_all(&scratch);
    Trial {
        task: task.id.clone(),
        index,
        outcome,
    }
}

async fn attempt(task: &Task, place: &Path, run: &Path, index: u32) -> Result<Outcome, String> {
    let _ = std::fs::remove_dir_all(place);
    copy_tree(&task.workspace, place).map_err(|e| format!("copying the workspace: {e}"))?;
    let (agent, mut history) = build(place, &task.spec.request)?;
    let (tx, mut rx) = unbounded_channel();
    let limit = Duration::from_secs(task.spec.timeout_secs);
    let running = async {
        let result =
            tokio::time::timeout(limit, agent.run(&mut history, &tx, Thinking::default())).await;
        drop(tx);
        result
    };
    let watching = async {
        let (mut tokens, mut stop, mut denied) = (0u64, "none", 0u32);
        while let Some(event) = rx.recv().await {
            match &event {
                AgentEvent::Usage { input, output, .. } => tokens += input + output,
                // Nobody is there to say yes: anything that asks is refused, and counted.
                AgentEvent::Approval { id, .. } => {
                    denied += 1;
                    agent.answer(id, false);
                }
                AgentEvent::Done => stop = "done",
                AgentEvent::StepLimit => stop = "step_limit",
                _ => {}
            }
        }
        (tokens, stop, denied)
    };
    let (result, (tokens, stop, denied)) = tokio::join!(running, watching);
    let stop = match result {
        Err(_) => "timeout",
        // The provider or saving failed: the trial says nothing about the harness.
        Ok(Err(e)) => return Err(e.to_string()),
        Ok(Ok(())) => stop,
    };
    // `{task}` in the check is the task's own folder, outside the copy the agent worked in, so the agent cannot
    // change the check that grades it.
    let folder = task.workspace.parent().unwrap_or(&task.workspace);
    let command = task
        .spec
        .check
        .replace("{task}", &folder.display().to_string());
    let checked = check(&command, place, limit).await;
    let graded = match &checked {
        Ok((passed, total, output)) => {
            serde_json::json!({"passed": passed, "total": total, "output": output})
        }
        Err(why) => serde_json::json!({"error": why}),
    };
    let trace = serde_json::json!({
        "task": task.id, "trial": index, "harness": format!("{:016x}", vivianne_lab::harness().version()),
        "stop": stop, "denied": denied, "tokens": tokens, "check": graded,
        "changes": changes(&task.workspace, place), "history": history,
    });
    let file = run.join("traces").join(format!("{}-{index}.json", task.id));
    std::fs::write(&file, trace.to_string())
        .map_err(|e| format!("writing {}: {e}", file.display()))?;
    let (passed, total, _) = checked?;
    Ok(Outcome::Scored {
        passed,
        total,
        tokens,
    })
}

/// The agent as `viv` builds it for a chat, in Auto mode, without memory: a trial must not see what an earlier one
/// left behind.
fn build(place: &Path, request: &str) -> Result<(Agent, Vec<Message>), String> {
    let model = env::model()?;
    let settings = vivianne_runtime::config::resolve(place, None);
    vivianne_tools::results::set_limit(settings.max_tool_result_bytes.value);
    let stored = vivianne_ai::host::settings_blocking();
    vivianne_runtime::profiler::set_enabled(env::profiler_in(&stored));
    vivianne_runtime::profiler::set_advice(env::profiler_advice_in(&stored));
    let mut toolbox = Toolbox::coding(place);
    let _ = vivianne_runtime::surface::prepare(&mut toolbox, place, &settings);
    let agent = Agent::new(
        env::provider()?,
        &model,
        Some(coding_system_prompt(place)),
        toolbox,
    )
    .with_max_steps(settings.max_agent_steps.value)
    .with_instructions(vec![place.display().to_string()]);
    agent.set_thread(&vivianne_runtime::orchestration::new_thread_id());
    agent.set_mode(Mode::Auto);
    Ok((agent, vec![Message::new(Role::User, request.to_owned())]))
}

/// Runs the check in the trial's workspace: criteria passed, criteria in all, and what it printed. A check that
/// cannot start or does not finish in time is an infrastructure failure.
async fn check(command: &str, place: &Path, limit: Duration) -> Result<(u32, u32, String), String> {
    let mut shell = shell(command);
    shell.current_dir(place).kill_on_drop(true);
    let output = tokio::time::timeout(limit, shell.output())
        .await
        .map_err(|_| "the check did not finish in time".to_owned())?
        .map_err(|e| format!("the check could not start: {e}"))?;
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let (passed, total) = suite::criteria(&text, output.status.success())
        .ok_or_else(|| format!("the check never started: {}", text.trim()))?;
    Ok((passed, total, text))
}

/// The command in the system shell.
#[cfg(windows)]
fn shell(command: &str) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("cmd");
    // As written: cmd does not read the backslash-escaped quotes an ordinary argument would get.
    cmd.raw_arg(format!("/C {command}"));
    cmd
}

/// The command in the system shell.
#[cfg(not(windows))]
fn shell(command: &str) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new("sh");
    cmd.args(["-c", command]);
    cmd
}

/// What the agent left in its copy, against the workspace it started from: each added, changed or deleted file, with
/// the new text of added and changed ones (up to 20 KB each), so a trace shows where the work landed.
fn changes(start: &Path, copy: &Path) -> serde_json::Value {
    const KEEP: usize = 20_000;
    let (before, after) = (files(start), files(copy));
    let mut out = Vec::new();
    for name in &after {
        let new = std::fs::read(copy.join(name)).unwrap_or_default();
        let kind = match before.contains(name) {
            false => "added",
            true if std::fs::read(start.join(name)).unwrap_or_default() != new => "changed",
            true => continue,
        };
        let text = String::from_utf8_lossy(&new);
        let text: String = text.chars().take(KEEP).collect();
        out.push(serde_json::json!({"file": name, "kind": kind, "text": text}));
    }
    for name in before.iter().filter(|name| !after.contains(name)) {
        out.push(serde_json::json!({"file": name, "kind": "deleted"}));
    }
    serde_json::Value::Array(out)
}

/// Every file under `root`, as paths relative to it with forward slashes, sorted.
fn files(root: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(name) = path.strip_prefix(root) {
                out.push(name.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn append(file: &Path, line: &str) -> Result<(), String> {
    use std::io::Write as _;
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)
        .map_err(|e| format!("opening {}: {e}", file.display()))?;
    writeln!(out, "{line}").map_err(|e| e.to_string())
}

const RESULTS_HEADER: &str = "run\tharness\tsplit\ttasks\ttrials\tvalid\tinvalid\tcriterion_rate\tall_pass_rate\ttokens_per_trial\tscore\tnoise";

#[allow(
    clippy::too_many_arguments,
    reason = "one row of results.tsv, column by column"
)]
fn record_result(
    lab: &Path,
    run: &str,
    split: Split,
    tasks: usize,
    trials: u32,
    raw: &Raw,
    weights: Weights,
    noise: Option<f64>,
) -> Result<(), String> {
    let file = lab.join("results.tsv");
    if !file.exists() {
        append(&file, RESULTS_HEADER)?;
    }
    let harness = run.split('-').nth(1).unwrap_or_default();
    append(
        &file,
        &format!(
            "{run}\t{harness}\t{}\t{tasks}\t{trials}\t{}\t{}\t{:.4}\t{:.4}\t{:.0}\t{:.4}\t{}",
            split.name(),
            raw.valid,
            raw.invalid,
            raw.criterion_rate,
            raw.all_pass_rate,
            raw.tokens_per_trial,
            raw.score(weights),
            noise.map_or_else(String::new, |n| format!("{n:.4}")),
        ),
    )
}

fn read_trials(lab: &Path, run: &str) -> Result<Vec<Trial>, String> {
    let file = lab.join("runs").join(run).join("trials.jsonl");
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("cannot read {}: {e}", file.display()))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).map_err(|e| format!("{}: {e}", file.display())))
        .collect()
}

fn compare(lab: &Path, mut args: Vec<String>, json: bool) -> Result<(), String> {
    let margin = take_flag(&mut args, "--margin").map(|m| {
        m.parse::<f64>()
            .unwrap_or_else(|_| usage("--margin takes a number"))
    });
    let [candidate, incumbent] = args.as_slice() else {
        usage("usage: viv lab compare <candidate-run> <incumbent-run> [--margin M]");
    };
    let (theirs, ours) = (read_trials(lab, candidate)?, read_trials(lab, incumbent)?);
    // Without a margin given, the larger measured noise of the two runs, or a point when neither was measured.
    let margin = margin.unwrap_or_else(|| {
        score::noise(&theirs)
            .into_iter()
            .chain(score::noise(&ours))
            .fold(0.01_f64, f64::max)
    });
    let verdict = score::compare(&theirs, &ours, Weights::default(), margin);
    let mine = score::scored_tasks(&theirs);
    let shared = score::scored_tasks(&ours)
        .into_iter()
        .filter(|task| mine.contains(task))
        .count();
    if shared == 0 {
        return Err(format!(
            "{candidate} and {incumbent} have no task with a valid trial in both: nothing to compare"
        ));
    }
    if json {
        println!(
            "{}",
            serde_json::to_string(&verdict).map_err(|e| e.to_string())?
        );
    } else {
        println!(
            "{candidate} {:.4} against {incumbent} {:.4}, margin {:.4}, error {:.4} (a gain must beat twice it): {}",
            verdict.candidate,
            verdict.incumbent,
            verdict.margin,
            verdict.error,
            if verdict.promote {
                "promote"
            } else {
                "keep the incumbent"
            }
        );
    }
    Ok(())
}
