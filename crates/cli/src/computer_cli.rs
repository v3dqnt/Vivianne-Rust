//! `viv computer "<command>"`: act on the screen from the terminal. A plain command ("open chrome then press ctrl+l"),
//! JSON steps, or, with a model that can see pictures, anything else ("search for cats"): the model looks at the
//! screen and says what to click. Anything that could cost something is asked about here.

use std::io::{BufRead, Read, Write};
use vivianne_runtime::eyes::ProviderEyes;
use vivianne_tools::screen::{self, Ask, Eyes};

/// Asks on the terminal and reads the answer from standard input.
struct Terminal;

impl Ask for Terminal {
    fn ask(&mut self, what: &str, hand: bool) -> bool {
        let why = if hand {
            " (could cost something, or the control is unnamed)"
        } else {
            ""
        };
        eprint!("viv: run {what}{why}? [y/N] ");
        let _ = std::io::stderr().flush();
        let mut line = String::new();
        std::io::stdin().lock().read_line(&mut line).is_ok()
            && matches!(line.trim(), "y" | "Y" | "yes")
    }
}

/// What `viv computer bar ...` was asked to do.
#[derive(Debug, PartialEq, Eq)]
enum BarCmd {
    /// Open the bar; `foreground` keeps this process, otherwise it is started again in the background.
    Start {
        foreground: bool,
        shortcut: String,
    },
    Stop,
    Status,
}

fn parse_bar(args: &[String]) -> Result<BarCmd, String> {
    match args {
        [only] if only == "stop" => return Ok(BarCmd::Stop),
        [only] if only == "status" => return Ok(BarCmd::Status),
        _ => {}
    }
    let mut foreground = false;
    let mut shortcut = vivianne_tools::computer::shortcut();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--foreground" => foreground = true,
            "--shortcut" => {
                shortcut = rest
                    .next()
                    .ok_or("--shortcut needs a value, like Ctrl+Alt+K")?
                    .clone()
            }
            other => {
                return Err(format!(
                    "unknown argument '{other}' (viv computer bar [--foreground] [--shortcut KEYS] | stop | status)"
                ));
            }
        }
    }
    Ok(BarCmd::Start {
        foreground,
        shortcut,
    })
}

fn pid_file() -> std::path::PathBuf {
    vivianne_tools::host::viv_home_path(&["computer", "bar.pid"])
}

fn recorded_pid() -> Option<u32> {
    std::fs::read_to_string(pid_file())
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Whether a process with this id is running (Windows: `tasklist`).
fn alive(pid: u32) -> bool {
    std::process::Command::new("tasklist")
        .args(["/FI", &format!("PID eq {pid}"), "/NH"])
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains(&pid.to_string()))
}

async fn bar(args: &[String]) -> Result<(), String> {
    match parse_bar(args)? {
        BarCmd::Status => {
            match recorded_pid().filter(|pid| alive(*pid)) {
                Some(pid) => println!("The command bar is running (process {pid})."),
                None => println!("The command bar is not running."),
            }
            Ok(())
        }
        BarCmd::Stop => {
            let Some(pid) = recorded_pid().filter(|pid| alive(*pid)) else {
                let _ = std::fs::remove_file(pid_file());
                println!("The command bar is not running.");
                return Ok(());
            };
            // Only the process this command started and recorded.
            let done = std::process::Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .output()
                .is_ok_and(|o| o.status.success());
            let _ = std::fs::remove_file(pid_file());
            println!(
                "{}",
                if done {
                    "Stopped the command bar.".to_owned()
                } else {
                    format!("Could not stop process {pid}.")
                }
            );
            Ok(())
        }
        BarCmd::Start {
            foreground: true,
            shortcut,
        } => {
            let runtime = tokio::runtime::Handle::current();
            if let Some(dir) = pid_file().parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let result = tokio::task::spawn_blocking(move || {
                let _ = std::fs::write(pid_file(), std::process::id().to_string());
                vivianne_runtime::bar::run_forever(&shortcut, runtime)
            })
            .await
            .map_err(|e| e.to_string())?;
            let _ = std::fs::remove_file(pid_file());
            result
        }
        BarCmd::Start {
            foreground: false,
            shortcut,
        } => {
            if let Some(pid) = recorded_pid().filter(|pid| alive(*pid)) {
                println!("The command bar is already running (process {pid}).");
                return Ok(());
            }
            let _ = std::fs::remove_file(pid_file());
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut command = std::process::Command::new(exe);
            command.args(["computer", "bar", "--foreground", "--shortcut", &shortcut]);
            command
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // No console window, and not tied to this one: it keeps running after the terminal closes.
                command.creation_flags(0x0000_0008 | 0x0800_0000);
            }
            let mut child = command
                .spawn()
                .map_err(|e| format!("could not start the bar: {e}"))?;
            for _ in 0..30 {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                    let _ = std::fs::remove_file(pid_file());
                    return Err(format!(
                        "the bar did not start: {shortcut} may be held by another program; try --shortcut"
                    ));
                }
                if recorded_pid() == Some(child.id()) {
                    println!(
                        "The command bar is running in the background. Press {shortcut} anywhere; `viv computer bar stop` ends it."
                    );
                    return Ok(());
                }
            }
            Err("the bar did not report that it started".to_owned())
        }
    }
}

pub async fn computer(args: &[String]) -> Result<(), String> {
    if args.first().map(String::as_str) == Some("bar") {
        return bar(&args[1..]).await;
    }
    request(args).await
}

async fn request(args: &[String]) -> Result<(), String> {
    let text = if args.is_empty() {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("could not read standard input: {e}"))?;
        text
    } else {
        args.join(" ")
    };
    if text.trim().is_empty() {
        return Err("usage: viv computer \"<request>\" (open, press, type, scroll, click, wait; JSON steps; or any request, which the chosen model does by looking at the screen)".to_owned());
    }
    // The mouse and keyboard calls block, so this runs off the async threads; the model is asked from inside it.
    let runtime = tokio::runtime::Handle::current();
    let done = tokio::task::spawn_blocking(move || {
        let mut eyes = ProviderEyes::chosen(runtime);
        screen::command(
            &text,
            &mut Terminal,
            eyes.as_mut().map(|e| e as &mut dyn Eyes),
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    println!("{done}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| (*a).to_owned()).collect()
    }

    #[test]
    fn bar_by_itself_starts_in_the_background_on_the_default_shortcut() {
        assert_eq!(
            parse_bar(&args(&[])),
            Ok(BarCmd::Start {
                foreground: false,
                shortcut: "Ctrl+Space".into()
            })
        );
    }

    #[test]
    fn foreground_and_a_shortcut_can_be_given() {
        assert_eq!(
            parse_bar(&args(&["--foreground", "--shortcut", "Ctrl+Alt+K"])),
            Ok(BarCmd::Start {
                foreground: true,
                shortcut: "Ctrl+Alt+K".into()
            })
        );
    }

    #[test]
    fn stop_and_status() {
        assert_eq!(parse_bar(&args(&["stop"])), Ok(BarCmd::Stop));
        assert_eq!(parse_bar(&args(&["status"])), Ok(BarCmd::Status));
    }

    #[test]
    fn nonsense_is_refused() {
        assert!(
            parse_bar(&args(&["--shortcut"])).is_err(),
            "a shortcut flag needs a value"
        );
        assert!(parse_bar(&args(&["frobnicate"])).is_err());
        assert!(parse_bar(&args(&["stop", "now"])).is_err());
    }
}
