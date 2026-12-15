//! Part of `session.rs`.

use super::*;

impl Session {
    /// Apply one thing the adapter reported.
    pub(super) fn apply(&self, event: AdapterEvent) {
        match event {
            AdapterEvent::Event { name, body } => {
                {
                    let mut st = self.st();
                    match name.as_str() {
                        "initialized" => st.initialized = true,
                        "stopped" => {
                            let thread_id = body.get("threadId").and_then(|t| t.as_i64()).unwrap_or_else(|| st.threads.first().map(|t| t.0).unwrap_or(1));
                            st.status = Status::Stopped;
                            st.stop = Some(Stop { thread_id, reason: s(&body, "reason").unwrap_or_else(|| "stopped".into()), text: s(&body, "text").or_else(|| s(&body, "description")), frame: None });
                        }
                        // The adapter says what it has now learned it can do.
                        "capabilities" => {
                            if let Some(new) = body.get("capabilities").and_then(|c| c.as_object()) {
                                let mut caps = self.caps.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some(c) = caps.as_object_mut() {
                                    for (k, v) in new {
                                        c.insert(k.clone(), v.clone());
                                    }
                                }
                            }
                        }
                        // What was read about the stack or the variables is out of date (the program changed something): read it again.
                        "invalidated" => {
                            let areas: Vec<&str> = body.get("areas").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
                            if areas.is_empty() || areas.iter().any(|a| matches!(*a, "all" | "stacks")) {
                                if let Some(stop) = st.stop.as_mut() {
                                    stop.frame = None;
                                }
                            }
                        }
                        "continued" => {
                            st.status = Status::Running;
                            st.stop = None;
                        }
                        "exited" => st.exit_code = body.get("exitCode").and_then(|c| c.as_i64()),
                        "terminated" => st.status = Status::Terminated,
                        "output" => {
                            let category = s(&body, "category").unwrap_or_else(|| "console".into());
                            if category != "telemetry" {
                                if let Some(text) = s(&body, "output") {
                                    // What the program wrote to stderr is marked so the agent can tell it from stdout.
                                    if category == "stderr" {
                                        st.output.push(&text.lines().map(|l| format!("[stderr] {l}\n")).collect::<String>());
                                    } else {
                                        st.output.push(&text);
                                    }
                                }
                            }
                        }
                        // Threads came or went: the list is asked for again when needed.
                        "thread" => st.threads.clear(),
                        "breakpoint" => {
                            if let Some(b) = body.get("breakpoint") {
                                let id = b.get("id").and_then(|i| i.as_i64());
                                let verified = b.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
                                let message = s(b, "message");
                                let line = b.get("line").and_then(|l| l.as_u64()).map(|l| l as u32);
                                if let Some(id) = id {
                                    for list in st.breakpoints.values_mut() {
                                        for bp in list.iter_mut().filter(|bp| bp.id == Some(id)) {
                                            bp.verified = verified;
                                            bp.message = message.clone();
                                            if line.is_some() && line != Some(bp.line) {
                                                bp.actual_line = line;
                                            }
                                        }
                                    }
                                    for f in st.functions.iter_mut().filter(|f| f.id == Some(id)) {
                                        f.verified = verified;
                                        f.message = message.clone();
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
                self.bump();
            }
            // Handled by the pump, which can start the second session or the program; nothing to record here.
            AdapterEvent::StartDebugging { .. } | AdapterEvent::RunInTerminal { .. } => {}
            AdapterEvent::Closed(why) => {
                {
                    let mut st = self.st();
                    st.status = Status::Terminated;
                    let tail = self.root.stderr_tail();
                    st.end_note = Some(if tail.is_empty() { why } else { format!("{why}\n{tail}") });
                }
                self.bump();
            }
        }
    }
}
