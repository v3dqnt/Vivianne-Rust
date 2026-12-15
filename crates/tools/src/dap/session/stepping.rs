//! Part of `session.rs`.

use super::*;

impl Session {
    /// The thread to run or step: the one that stopped, else the first the adapter has.
    pub(super) async fn thread_for_run(&self) -> Result<i64, String> {
        if let Some(stop) = self.current_stop() {
            return Ok(stop.thread_id);
        }
        self.threads().await?.first().map(|t| t.0).ok_or_else(|| "the program has no threads yet".to_string())
    }

    /// `continue`, `next`, `stepIn` or `stepOut`, then wait for the program to stop or end. When `wait` runs out first the program is
    /// still running and that is said, not failed: a later call sees the stop when it comes.
    pub async fn resume(&self, command: &str, wait: Duration) -> Result<Outcome, String> {
        self.resume_with(command, wait, StepOpts::default()).await
    }

    /// The same, with the step's granularity (`statement`, `line`, `instruction`) or `singleThread` where the adapter offers them.
    pub async fn resume_with(&self, command: &str, wait: Duration, opts: StepOpts) -> Result<Outcome, String> {
        self.require_live()?;
        let thread = self.thread_for_run().await?;
        let mut args = json!({ "threadId": thread });
        if let Some(g) = &opts.granularity {
            if command == "continue" {
                return Err("granularity applies to steps, not to continue".into());
            }
            if !matches!(g.as_str(), "statement" | "line" | "instruction") {
                return Err(format!("granularity is statement, line or instruction, not '{g}'"));
            }
            self.need("supportsSteppingGranularity", "a step granularity")?;
            args["granularity"] = json!(g);
        }
        if opts.single_thread {
            self.need("supportsSingleThreadExecutionRequests", "running a single thread")?;
            args["singleThread"] = json!(true);
        }
        {
            let mut st = self.st();
            st.stop = None;
            st.status = Status::Running;
        }
        self.client().request(command, args, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(self.outcome(wait).await)
    }

    pub(super) async fn outcome(&self, wait: Duration) -> Outcome {
        self.wait_until(wait, |st| matches!(st.status, Status::Stopped | Status::Terminated)).await;
        match self.status() {
            Status::Stopped => {
                self.fetch_top_frame().await;
                self.current_stop().map(Outcome::Stopped).unwrap_or(Outcome::StillRunning)
            }
            Status::Terminated => Outcome::Exited { code: self.exit_code() },
            _ => Outcome::StillRunning,
        }
    }

    /// Ask the program to stop. Says where it stopped, or that it did not within the wait: never that it paused when it did not.
    pub async fn pause(&self, wait: Duration) -> Result<Outcome, String> {
        self.require_live()?;
        if self.status() == Status::Stopped {
            return Ok(self.current_stop().map(Outcome::Stopped).unwrap_or(Outcome::StillRunning));
        }
        let thread = self.thread_for_run().await?;
        self.client().request("pause", json!({ "threadId": thread }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(self.outcome(wait).await)
    }

    pub(super) fn require_live(&self) -> Result<(), String> {
        if self.is_live() {
            Ok(())
        } else {
            Err(match self.end_note() {
                Some(note) => format!("the debug session has ended: {note}"),
                None => "the debug session has ended".to_string(),
            })
        }
    }

    /// Learn the top frame of the current stop, so the agent is told where it is and `scopes` and `evaluate` have a frame to use.
    pub(super) async fn fetch_top_frame(&self) {
        let Some(stop) = self.current_stop() else { return };
        if stop.frame.is_some() {
            return;
        }
        if let Ok(frames) = self.stack_frames(stop.thread_id, 1).await {
            if let Some(top) = frames.into_iter().next() {
                if let Some(cur) = self.st().stop.as_mut() {
                    if cur.thread_id == stop.thread_id {
                        cur.frame = Some(top);
                    }
                }
            }
        }
    }

    // ── Looking ──────────────────────────────────────────────────────────────

    pub async fn threads(&self) -> Result<Vec<(i64, String)>, String> {
        let body = self.client().request("threads", Value::Null, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let list: Vec<(i64, String)> = body.get("threads").and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|t| Some((t.get("id")?.as_i64()?, s(t, "name").unwrap_or_default()))).collect()).unwrap_or_default();
        self.st().threads = list.clone();
        Ok(list)
    }

    pub(super) async fn stack_frames(&self, thread_id: i64, levels: i64) -> Result<Vec<Frame>, String> {
        let body = self.client().request("stackTrace", json!({ "threadId": thread_id, "startFrame": 0, "levels": levels }), FRAME_WAIT).await.map_err(|e| e.message)?;
        Ok(body
            .get("stackFrames")
            .and_then(|f| f.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|f| {
                        Some(Frame {
                            ip: f.get("instructionPointerReference").and_then(|i| i.as_str()).map(String::from),
                            id: f.get("id")?.as_i64()?,
                            name: s(f, "name").unwrap_or_default(),
                            path: f.pointer("/source/path").and_then(|p| p.as_str()).map(String::from),
                            line: f.get("line").and_then(|l| l.as_i64()).unwrap_or(0),
                            column: f.get("column").and_then(|c| c.as_i64()).unwrap_or(0),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The call stack of the stopped thread (at most `levels`, and never more than `MAX_FRAMES`).
    pub async fn stack_trace(&self, levels: Option<i64>) -> Result<Vec<Frame>, String> {
        self.require_live()?;
        let stop = self.current_stop().ok_or("the program is not stopped: there is no call stack to read")?;
        self.stack_frames(stop.thread_id, levels.unwrap_or(20).clamp(1, MAX_FRAMES)).await
    }

    /// The frame to use when none is given: the top one of the current stop.
    pub(super) fn frame_or_top(&self, frame_id: Option<i64>) -> Result<i64, String> {
        frame_id.or_else(|| self.current_stop().and_then(|s| s.frame.map(|f| f.id))).ok_or_else(|| "no frame to use: the program is not stopped, or give frame_id from stack_trace".to_string())
    }

    pub async fn scopes(&self, frame_id: Option<i64>) -> Result<Vec<Scope>, String> {
        self.require_live()?;
        let frame = self.frame_or_top(frame_id)?;
        let body = self.client().request("scopes", json!({ "frameId": frame }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(body
            .get("scopes")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|c| Some(Scope { name: s(c, "name")?, reference: c.get("variablesReference")?.as_i64()?, expensive: c.get("expensive").and_then(|e| e.as_bool()).unwrap_or(false) })).collect())
            .unwrap_or_default())
    }

    /// The children of a scope or of a structured variable: `count` of them from `start`, at most `MAX_VARIABLES`.
    pub async fn variables(&self, reference: i64, start: Option<i64>, count: Option<i64>) -> Result<Vec<Variable>, String> {
        self.require_live()?;
        let mut args = json!({ "variablesReference": reference, "count": count.unwrap_or(100).clamp(1, MAX_VARIABLES) });
        if let Some(st) = start.filter(|s| *s > 0) {
            args["start"] = json!(st);
        }
        let body = self.client().request("variables", args, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(body
            .get("variables")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().filter_map(|v| Some(Variable { name: s(v, "name")?, value: s(v, "value").unwrap_or_default(), kind: s(v, "type"), reference: v.get("variablesReference").and_then(|r| r.as_i64()).unwrap_or(0) })).collect())
            .unwrap_or_default())
    }

    /// Evaluate an expression in a frame (the top one by default). This can run code in the program: it is a run-tier action.
    pub async fn evaluate(&self, expression: &str, frame_id: Option<i64>, context: &str) -> Result<Evaluated, String> {
        self.require_live()?;
        let mut args = json!({ "expression": expression, "context": context });
        // A running program has no frame; adapters that can evaluate globals then do so.
        if let Ok(f) = self.frame_or_top(frame_id) {
            args["frameId"] = json!(f);
        } else if frame_id.is_some() {
            return Err("that frame is not available".into());
        }
        let body = self.client().request("evaluate", args, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(Evaluated { result: s(&body, "result").unwrap_or_default(), kind: s(&body, "type"), reference: body.get("variablesReference").and_then(|r| r.as_i64()).unwrap_or(0) })
    }

    pub async fn set_variable(&self, reference: i64, name: &str, value: &str) -> Result<String, String> {
        self.require_live()?;
        if !self.capability("supportsSetVariable") {
            return Err("this debug adapter can't set variables".into());
        }
        let body = self.client().request("setVariable", json!({ "variablesReference": reference, "name": name, "value": value }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(s(&body, "value").unwrap_or_else(|| value.to_string()))
    }
}
