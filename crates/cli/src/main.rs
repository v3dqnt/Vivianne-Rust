//! `viv`: headless chat through the runtime, and the machine commands.
//!
//! - `viv [prompt]` chats here. Configuration is by environment, see `vivianne_providers::env`.
//! - `viv machine ...` saves and checks machines; `viv --machine <label> --workspace <dir> <prompt>` runs a prompt on
//!   one; `viv [--session S] server ...` and `viv [--session S] remote-client-bridge` are the machine's side.
//! - `viv sync` keeps conversations the same across devices (`sync_cli.rs`).
//! - `viv work` does jobs sent from the phone (`work_cli.rs`).
//! - `viv serve` runs the app's engine with no window (`serve_cli.rs`).
//! - `viv lab eval|compare` runs the task suite in `lab/` and compares runs (`lab_cli.rs`).
//! - `viv apps ...` serves the micro-app API and approves, switches off or forgets apps (`apps_cli.rs`).

mod apps_cli;
mod computer_cli;
mod inspect;
mod lab_cli;
mod lab_loop;
mod lab_observe;
mod lsp_cli;
mod remote_cli;
mod serve_cli;
mod sync_cli;
mod systemone_cli;
mod thread_query;
mod work_cli;

use std::io::{IsTerminal, Write};

use tokio::sync::mpsc::unbounded_channel;
use vivianne_core::{Message, Mode, Role, Thinking};
use vivianne_providers::env;
use vivianne_remote::memory::ProjectMemory;
use vivianne_runtime::{Agent, AgentEvent, coding_system_prompt};
use vivianne_tools::Toolbox;

#[tokio::main]
async fn main() {
    vivianne_tools::confinement::run_sandbox_helper_if_asked();
    if let Err(message) = run().await {
        eprintln!("viv: {message}");
        std::process::exit(1);
    }
}

/// Removes `--flag value` from the arguments and returns the value.
fn take_flag(args: &mut Vec<String>, flag: &str) -> Option<String> {
    let at = args.iter().position(|a| a == flag)?;
    let value = args.get(at + 1).cloned()?;
    args.drain(at..=at + 1);
    Some(value)
}

async fn run() -> Result<(), String> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let session =
        vivianne_remote::socket::resolve_session(take_flag(&mut args, "--session").as_deref());
    if let Some(label) = take_flag(&mut args, "--machine") {
        return remote_cli::run_on_machine(&label, args).await;
    }
    // The read-only commands: a usage error exits 2, a failed check exits 1 (R5.2).
    let rest = || args[1..].to_vec();
    let inspected = match args.first().map(String::as_str) {
        Some("status") => Some(inspect::status(rest()).map(|()| true)),
        Some("doctor") => Some(inspect::doctor(rest())),
        Some("config") => Some(inspect::config_cmd(rest()).map(|()| true)),
        Some("sessions") => Some(inspect::sessions(rest()).map(|()| true)),
        Some("session") => Some(inspect::session(rest()).map(|()| true)),
        Some("profiles") => Some(inspect::profiles_cmd(rest()).map(|()| true)),
        Some("thread") => Some(inspect::thread_cmd(rest()).map(|()| true)),
        Some("trust") => Some(inspect::trust_cmd(rest())),
        _ => None,
    };
    match inspected {
        Some(Ok(true)) => return Ok(()),
        Some(Ok(false)) => std::process::exit(1),
        Some(Err(inspect::Usage(why))) => {
            eprintln!("viv: {why}");
            std::process::exit(2);
        }
        None => {}
    }
    match args.first().map(String::as_str) {
        Some("machine") => return remote_cli::machine(args[1..].to_vec()).await,
        Some("server") => return remote_cli::server(&session, &args[1..]).await,
        Some("serve") => return serve_cli::serve(&args[1..]),
        Some("sync") => return sync_cli::run(&args[1..]).await,
        Some("work") => return work_cli::run(&args[1..]).await,
        Some("acp") => return serve_acp(&args[1..]).await,
        Some("systemone") => return systemone_cli::systemone(args[1..].to_vec()).await,
        Some("lsp") => return lsp_cli::lsp(args[1..].to_vec()).await,
        Some("computer") => return computer_cli::computer(&args[1..]).await,
        Some("apps") => return apps_cli::apps(args[1..].to_vec()).await,
        Some("lab") => return lab_cli::lab(args[1..].to_vec()).await,
        Some("remote-client-bridge") => return remote_cli::bridge_host(&session, &args[1..]).await,
        _ => {}
    }
    chat_here(args).await
}

/// `viv acp`: serves the Agent Client Protocol on standard input and output until the client closes them.
async fn serve_acp(rest: &[String]) -> Result<(), String> {
    if !rest.is_empty() {
        return Err("viv acp takes no arguments".to_owned());
    }
    let host = vivianne_remote::acp::Host {
        build: std::sync::Arc::new(|folder: &std::path::Path| {
            vivianne_remote::acp::standard_build(folder, coding_system_prompt(folder))
        }),
        threads: std::sync::Arc::new(vivianne_remote::acp::Standard),
    };
    let input = tokio::io::BufReader::new(tokio::io::stdin());
    vivianne_remote::acp::serve(host, input, tokio::io::stdout())
        .await
        .map_err(|e| e.to_string())
}

/// Whether an answer to a question of allow-or-not says yes.
pub(crate) fn is_yes(answer: &str) -> bool {
    matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

/// Takes `--plan`, `--ask` or `--auto` out of the arguments: what the agent may do. Without one it is Auto, as it
/// always was here; Ask makes every change wait for a yes at the terminal.
fn take_mode(args: &mut Vec<String>) -> Result<Mode, String> {
    let named: Vec<(&str, Mode)> = [
        ("--plan", Mode::Plan),
        ("--ask", Mode::Ask),
        ("--auto", Mode::Auto),
    ]
    .into_iter()
    .filter(|(flag, _)| args.iter().any(|a| a == flag))
    .collect();
    args.retain(|a| !matches!(a.as_str(), "--plan" | "--ask" | "--auto"));
    match named.as_slice() {
        [] => Ok(Mode::Auto),
        [(_, mode)] => Ok(*mode),
        _ => Err("pass only one of --plan, --ask, --auto".to_owned()),
    }
}

async fn chat_here(mut args: Vec<String>) -> Result<(), String> {
    let mode = take_mode(&mut args)?;
    let model = env::model()?;
    lab_loop::install_profile(&model);
    let workdir = std::env::current_dir().map_err(|e| e.to_string())?;
    let settings = vivianne_runtime::config::resolve(&workdir, None);
    vivianne_tools::results::set_limit(settings.max_tool_result_bytes.value);
    let mut toolbox = Toolbox::coding(&workdir);
    if let Some(warning) = vivianne_runtime::surface::prepare(&mut toolbox, &workdir, &settings) {
        eprintln!("viv: {warning}");
    }
    let stored = vivianne_ai::host::settings_blocking();
    vivianne_runtime::profiler::set_enabled(env::profiler_in(&stored));
    vivianne_runtime::profiler::set_advice(env::profiler_advice_in(&stored));
    let provider = env::provider()?;
    let memory = ProjectMemory::new(&workdir, provider.id(), &model);
    memory.equip(&mut toolbox);
    let mut agent = Agent::new(
        provider,
        &model,
        Some(coding_system_prompt(&workdir)),
        toolbox,
    )
    .with_max_steps(settings.max_agent_steps.value)
    // The project's instruction files, the clock and the terminal's place, as the app adds them.
    .with_instructions(vec![workdir.display().to_string()]);
    // What each run changed, per file with line counts.
    if let Ok(recorder) =
        vivianne_runtime::changes::Recorder::new(&workdir, settings.change_limits())
    {
        agent = agent.with_changes(std::sync::Arc::new(recorder));
    }
    agent = vivianne_runtime::attachments::equip(agent);
    agent = memory.attach(vivianne_runtime::edits::attach(agent, &workdir));
    // A question needs a person at the keyboard; a piped run decides for itself.
    if std::io::stdin().is_terminal() {
        agent = agent.with_questions();
    }
    let thread = vivianne_runtime::orchestration::new_thread_id();
    agent.set_thread(&thread);
    agent.set_mode(mode);
    let mut history = Vec::new();

    let prompt = args.join(" ");
    if !prompt.is_empty() {
        return ask(&agent, &memory, &thread, &mut history, prompt).await;
    }
    // One line at a time, so a question to the person in the middle of a run can read its answer from the same input.
    let (mut planning, before) = (mode == Mode::Plan, Mode::Ask);
    for line in std::io::stdin().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let line = line.trim();
        if line == "/approve" && planning {
            // As the Approve button does: plan mode off, then the agent is told to carry the plan out.
            planning = false;
            agent.set_mode(before);
            ask(
                &agent,
                &memory,
                &thread,
                &mut history,
                vivianne_core::APPROVE_PLAN_MESSAGE.to_owned(),
            )
            .await?;
        } else if !line.is_empty() {
            ask(&agent, &memory, &thread, &mut history, line.to_owned()).await?;
        }
    }
    Ok(())
}

/// Runs one message to its end, printing what happens. A change that needs a yes is asked about on the terminal.
async fn ask(
    agent: &Agent,
    memory: &ProjectMemory,
    thread: &str,
    history: &mut Vec<Message>,
    prompt: String,
) -> Result<(), String> {
    history.push(Message::new(Role::User, prompt));
    let request = memory.bring(history, thread).await;
    let (tx, mut rx) = unbounded_channel();
    let run = async {
        let result = agent.run(history, &tx, Thinking::default()).await;
        drop(tx);
        result
    };
    let events = async {
        while let Some(event) = rx.recv().await {
            print_event(&event);
            if let AgentEvent::Approval { id, .. } = &event {
                eprint!("allow? [y/N] ");
                let answer = tokio::task::spawn_blocking(|| {
                    let mut answer = String::new();
                    let _ = std::io::stdin().read_line(&mut answer);
                    answer
                })
                .await
                .unwrap_or_default();
                agent.answer(id, is_yes(&answer));
            }
            if let AgentEvent::Question { id, questions } = &event {
                loop {
                    let answer = ask_on_terminal(questions).await;
                    for item in &answer.answers {
                        for said in item.selected.iter().chain(&item.custom) {
                            memory.heard(said);
                        }
                    }
                    match agent.answer_questions(id, answer) {
                        Ok(()) => break,
                        Err(why) => eprintln!("{why}; try again"),
                    }
                }
            }
        }
    };
    let (result, ()) = tokio::join!(run, events);
    memory.note(history, thread, &request).await;
    println!();
    result.map_err(|e| e.to_string())
}

/// Puts each question to the person on the terminal, one at a time, and reads a line for each.
async fn ask_on_terminal(
    questions: &[vivianne_interaction::Question],
) -> vivianne_interaction::Answer {
    use vivianne_interaction::terminal;
    let mut answers = Vec::new();
    for q in questions {
        eprint!("\n{}", terminal::show(q));
        loop {
            eprint!("{}", terminal::hint(q));
            let line = tokio::task::spawn_blocking(|| {
                let mut line = String::new();
                let _ = std::io::stdin().read_line(&mut line);
                line
            })
            .await
            .unwrap_or_default();
            match terminal::read(q, &line) {
                Ok(item) => {
                    answers.push(item);
                    break;
                }
                Err(why) => eprintln!("{why}"),
            }
        }
    }
    vivianne_interaction::Answer { answers }
}

#[allow(clippy::match_same_arms)]
fn print_event(event: &AgentEvent) {
    match event {
        AgentEvent::Text(piece) => {
            print!("{piece}");
            let _ = std::io::stdout().flush();
        }
        AgentEvent::ToolStart { name, args, .. } => eprintln!("\n[{name}] {args}"),
        AgentEvent::ToolEnd {
            is_error: true,
            output,
            ..
        } => eprintln!("[failed] {output}"),
        AgentEvent::Thought(_)
        | AgentEvent::ToolEnd { .. }
        | AgentEvent::Usage { .. }
        | AgentEvent::Done => {}
        AgentEvent::Approval { title, .. } => eprintln!("[asks] {title}"),
        AgentEvent::Question { .. } => {}
        AgentEvent::Nudge { from, text } => eprintln!("\n[{from}] {text}"),
        AgentEvent::StepLimit => eprintln!("\n[stopped: step limit]"),
        AgentEvent::Stopped => eprintln!("\n[stopped]"),
        AgentEvent::Retrying {
            attempt,
            max_attempts,
            delay,
            reason,
        } => {
            eprintln!(
                "\n[retry {attempt}/{max_attempts} in {}s] {reason}",
                delay.as_secs()
            );
        }
        AgentEvent::Fallback { to, reason, .. } => eprintln!("\n[switched to {to}] {reason}"),
        AgentEvent::Compacted { before, after } => {
            eprintln!("\n[condensed the conversation: {before} to {after} tokens]");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_mode_flag_is_taken_out_and_none_means_auto_and_two_is_refused() {
        let mut a = args(&["--plan", "fix", "it"]);
        assert_eq!(take_mode(&mut a), Ok(Mode::Plan));
        assert_eq!(a, ["fix", "it"]);
        assert_eq!(take_mode(&mut args(&["hello"])), Ok(Mode::Auto));
        assert_eq!(take_mode(&mut args(&["--ask"])), Ok(Mode::Ask));
        assert!(take_mode(&mut args(&["--plan", "--auto"])).is_err());
    }

    #[test]
    fn only_a_yes_allows() {
        assert!(is_yes("y\n") && is_yes(" YES "));
        assert!(!is_yes("") && !is_yes("n") && !is_yes("yeah"));
    }
}
