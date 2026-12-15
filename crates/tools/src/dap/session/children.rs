//! Part of `session.rs`.

use super::*;

impl Session {
    /// End the session: ask the adapter to stop the program, then end the adapter and its whole tree.
    /// A child session ended: forget its connection, and look at the root again if it was the one in focus.
    pub(super) fn drop_child(&self, child: &Arc<DapClient>) {
        self.children.lock().unwrap_or_else(|e| e.into_inner()).retain(|c| !Arc::ptr_eq(c, child));
        let mut focus = self.focus.lock().unwrap_or_else(|e| e.into_inner());
        if Arc::ptr_eq(&focus, child) {
            *focus = self.root.clone();
        }
        drop(focus);
        self.bump();
    }

    /// A child session starts without asking when it only attaches to a process the user's launch already started, or runs the same program;
    /// anything else it wants to run is put to the user first. Returns what to ask, or `None`.
    pub(crate) fn child_needs_approval(request: &Value, parent_program: &str) -> Option<String> {
        if request.get("request").and_then(|r| r.as_str()) == Some("attach") {
            return None;
        }
        let configuration = request.get("configuration").unwrap_or(&Value::Null);
        let runs = configuration.get("runtimeExecutable").or_else(|| configuration.get("command")).and_then(|v| v.as_str());
        let program = configuration.get("program").and_then(|v| v.as_str());
        if runs.is_none() && program.map(|p| p == parent_program).unwrap_or(program.is_none()) {
            return None;
        }
        let args = configuration.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        Some(format!("the debug adapter wants to start another program in this session: {} {}", runs.or(program).unwrap_or("?"), args).trim_end().to_string())
    }

    pub(super) async fn allow_and_open_child(self: &Arc<Self>, request: &Value) -> Result<(), String> {
        if let Some(what) = Self::child_needs_approval(request, &self.root_program) {
            let allowed = match &self.approver {
                Some(ask) => ask(what).await,
                None => false,
            };
            if !allowed {
                return Err("the user did not allow it".into());
            }
        }
        self.open_child(request).await
    }

    /// The adapter asks for a command to be run in a terminal. The user is asked, with the command in full; if they allow it, it runs with
    /// the filtered environment (plus what the adapter asked for, where `null` unsets), its output is kept with the session's, and it is
    /// ended with the session.
    pub(super) async fn run_in_terminal(self: &Arc<Self>, request: &Value) -> Result<Value, String> {
        let args: Vec<String> = request.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        let Some((program, rest)) = args.split_first() else { return Err("no command was given".into()) };
        let cwd = request.get("cwd").and_then(|c| c.as_str()).filter(|c| !c.is_empty()).unwrap_or(&self.cwd).to_string();
        let env: super::super::client::Env = request.get("env").and_then(|e| e.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().map(String::from))).collect()).unwrap_or_default();
        let allowed = match &self.approver {
            Some(ask) => ask(format!("the debug adapter wants to run `{}` in {cwd}", args.join(" "))).await,
            None => false,
        };
        if !allowed {
            return Err("the user did not allow it".into());
        }
        let spec = super::super::client::adapter_spec(program, rest, &cwd, &env);
        let mut child = vivianne_sandbox::spawn::spawn(spec).map_err(|e| format!("couldn't start {program}: {e}"))?;
        let pid = child.pid();
        for (stream, label) in [(child.stdout.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), ""), (child.stderr.take().map(|s| Box::new(s) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), "[stderr] ")] {
            if let Some(stream) = stream {
                let weak = Arc::downgrade(self);
                tokio::spawn(async move {
                    use tokio::io::AsyncBufReadExt;
                    let mut lines = tokio::io::BufReader::new(stream).lines();
                    while let Ok(Some(line)) = lines.next_line().await {
                        let Some(me) = weak.upgrade() else { break };
                        me.st().output.push(&format!("{label}{line}\n"));
                        me.bump();
                    }
                });
            }
        }
        self.terminals.lock().unwrap_or_else(|e| e.into_inner()).push(Terminal { _child: child });
        Ok(json!({ "processId": pid }))
    }

    /// The adapter asked for another session on its server (`startDebugging`): connect, run the handshake with the configuration it chose,
    /// give it the breakpoints, and make it the one run control talks to.
    pub(super) fn open_child(self: &Arc<Self>, request: &Value) -> futures::future::BoxFuture<'static, Result<(), String>> {
        // Boxed: a child's events can ask for a grandchild, so the future type would otherwise contain itself.
        let (me, request) = (self.clone(), request.clone());
        Box::pin(async move { me.open_child_inner(&request).await })
    }

    pub(super) async fn open_child_inner(self: &Arc<Self>, request: &Value) -> Result<(), String> {
        let port = self.root.port().ok_or("this adapter has no port a second session could connect to")?;
        let (child, events) = DapClient::connect(port).await?;
        child.accept_start_debugging();
        if self.approver.is_some() {
            child.accept_run_in_terminal();
        }
        let initialized = Arc::new(tokio::sync::Notify::new());
        tokio::spawn(child_pump(Arc::downgrade(self), child.clone(), events, initialized.clone()));
        let fail = |child: Arc<DapClient>, why: String| async move {
            child.dispose().await;
            Err::<(), String>(why)
        };
        let caps = match child
            .request(
                "initialize",
                json!({ "clientID": "vivianne", "clientName": "Vivianne", "adapterID": self.adapter, "linesStartAt1": true, "columnsStartAt1": true, "pathFormat": "path", "supportsVariableType": true, "supportsInvalidatedEvent": true,
                        "supportsRunInTerminalRequest": self.approver.is_some(), "supportsStartDebuggingRequest": true, "supportsMemoryReferences": false, "supportsProgressReporting": false }),
                REQUEST_TIMEOUT,
            )
            .await
        {
            Ok(c) => c,
            Err(e) => return fail(child, e.message).await,
        };
        let kind = request.get("request").and_then(|r| r.as_str()).filter(|r| *r == "attach").unwrap_or("launch");
        let mut configuration = request.get("configuration").cloned().filter(|c| c.is_object()).unwrap_or_else(|| json!({}));
        if configuration.get("cwd").is_none() {
            configuration["cwd"] = json!(self.cwd);
        }
        let launched = match child.send(kind, configuration).await {
            Ok(rx) => rx,
            Err(e) => return fail(child, e.message).await,
        };
        if tokio::time::timeout(INITIALIZED_WAIT, initialized.notified()).await.is_err() {
            return fail(child, "the child session never said it was ready".into()).await;
        }
        self.children.lock().unwrap_or_else(|e| e.into_inner()).push(child.clone());
        let (files, functions, filters) = {
            let st = self.st();
            (st.breakpoints.keys().cloned().collect::<Vec<_>>(), st.functions.clone(), st.exception_filters.clone())
        };
        for path in files {
            let wanted = self.st().breakpoints.get(&path).cloned().unwrap_or_default();
            let items: Vec<Value> = wanted.iter().map(|b| b.item()).collect();
            let _ = child.request("setBreakpoints", json!({ "source": { "path": path }, "breakpoints": items }), REQUEST_TIMEOUT).await;
        }
        if !functions.is_empty() {
            let items: Vec<Value> = functions.iter().map(|f| if let Some(c) = &f.condition { json!({ "name": f.name, "condition": c }) } else { json!({ "name": f.name }) }).collect();
            let _ = child.request("setFunctionBreakpoints", json!({ "breakpoints": items }), REQUEST_TIMEOUT).await;
        }
        let (instructions, data) = {
            let st = self.st();
            (st.instructions.clone(), st.data.clone())
        };
        if !instructions.is_empty() {
            let _ = child.request("setInstructionBreakpoints", json!({ "breakpoints": instructions.iter().map(instruction_item).collect::<Vec<_>>() }), REQUEST_TIMEOUT).await;
        }
        if !data.is_empty() {
            let _ = child.request("setDataBreakpoints", json!({ "breakpoints": data.iter().map(data_item).collect::<Vec<_>>() }), REQUEST_TIMEOUT).await;
        }
        if !filters.is_empty() {
            let _ = child.request("setExceptionBreakpoints", json!({ "filters": filters }), REQUEST_TIMEOUT).await;
        }
        if caps.get("supportsConfigurationDoneRequest").and_then(|v| v.as_bool()) == Some(true) {
            if let Err(e) = child.request("configurationDone", Value::Null, REQUEST_TIMEOUT).await {
                self.drop_child(&child);
                return fail(child, e.message).await;
            }
        }
        if let Err(e) = child.answer(kind, launched, REQUEST_TIMEOUT).await {
            self.drop_child(&child);
            return fail(child, e.message).await;
        }
        // The program runs in the child: it is what the agent steers from here on.
        *self.focus.lock().unwrap_or_else(|e| e.into_inner()) = child;
        {
            let mut st = self.st();
            // A stop the child already reported stays: only a session still starting becomes "running".
            if st.status == Status::Launching {
                st.status = Status::Running;
            }
        }
        self.bump();
        Ok(())
    }

    pub async fn terminate(&self) {
        // Children first: each is asked to end its program, then closed.
        let kids: Vec<Arc<DapClient>> = std::mem::take(&mut *self.children.lock().unwrap_or_else(|e| e.into_inner()));
        for kid in kids {
            if !kid.is_closed() {
                let _ = kid.request("disconnect", json!({ "terminateDebuggee": true }), Duration::from_secs(3)).await;
            }
            kid.dispose().await;
        }
        *self.focus.lock().unwrap_or_else(|e| e.into_inner()) = self.root.clone();
        self.terminals.lock().unwrap_or_else(|e| e.into_inner()).clear();
        if self.is_live() {
            if self.capability("supportsTerminateRequest") {
                let _ = self.root.request("terminate", Value::Null, Duration::from_secs(3)).await;
            }
            let _ = self.root.request("disconnect", json!({ "terminateDebuggee": true }), Duration::from_secs(3)).await;
        }
        self.root.dispose().await;
        {
            let mut st = self.st();
            st.status = Status::Terminated;
        }
        self.bump();
    }
}
