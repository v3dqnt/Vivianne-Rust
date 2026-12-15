//! Part of `session.rs`.

use super::*;

impl Session {
    /// Start a session over a connected client. See the module doc for the order.
    pub async fn start(spec: StartSpec, client: Arc<DapClient>, events: mpsc::UnboundedReceiver<AdapterEvent>) -> Result<Arc<Session>, String> {
        let StartSpec { id, adapter, children, program, cwd, request, request_arguments, breakpoints, approver } = spec;
        let (adapter, program, cwd) = (adapter.as_str(), program.as_str(), cwd.as_str());
        let fail = |client: Arc<DapClient>, why: String| async move {
            let tail = client.stderr_tail();
            client.dispose().await;
            Err::<Arc<Session>, String>(explain_failure(adapter, &why, &tail))
        };
        let wants_children = children && client.port().is_some();
        if wants_children {
            client.accept_start_debugging();
        }
        if approver.is_some() {
            client.accept_run_in_terminal();
        }
        let caps = match client
            .request(
                "initialize",
                json!({
                    "clientID": "vivianne",
                    "clientName": "Vivianne",
                    "adapterID": adapter,
                    "linesStartAt1": true,
                    "columnsStartAt1": true,
                    "pathFormat": "path",
                    "supportsVariableType": true,
                    "supportsInvalidatedEvent": true,
                    // Nothing the adapter asks of the client is offered: it starts the program itself.
                    "supportsRunInTerminalRequest": approver.is_some(),
                    "supportsStartDebuggingRequest": wants_children,
                    "supportsMemoryReferences": false,
                    "supportsProgressReporting": false,
                }),
                REQUEST_TIMEOUT,
            )
            .await
        {
            Ok(c) => c,
            Err(e) => return fail(client, e.message).await,
        };
        let (tick, _) = watch::channel(0u64);
        let session = Arc::new(Session {
            id,
            adapter: adapter.to_string(),
            program: program.to_string(),
            cwd: cwd.to_string(),
            root: client.clone(),
            approver: approver.clone(),
            terminals: StdMutex::new(Vec::new()),
            root_program: program.to_string(),
            focus: StdMutex::new(client.clone()),
            children: StdMutex::new(Vec::new()),
            caps: StdMutex::new(if caps.is_object() { caps } else { json!({}) }),
            state: StdMutex::new(State {
                status: Status::Launching,
                stop: None,
                threads: Vec::new(),
                breakpoints: BTreeMap::new(),
                functions: Vec::new(),
                instructions: Vec::new(),
                data: Vec::new(),
                exception_filters: Vec::new(),
                output: Output::default(),
                exit_code: None,
                initialized: false,
                end_note: None,
            }),
            tick,
        });
        tokio::spawn(pump(Arc::downgrade(&session), client.clone(), events));

        // `launch` goes out now and is answered after `configurationDone`.
        let launch = match client.send(request, request_arguments).await {
            Ok(rx) => rx,
            Err(e) => return fail(client, e.message).await,
        };
        let ready = session.wait_until(INITIALIZED_WAIT, |st| st.initialized || st.status == Status::Terminated).await;
        if !ready || session.status() == Status::Terminated {
            let why = session.end_note().unwrap_or_else(|| "the debug adapter never said it was ready (no `initialized` event)".into());
            return fail(client, why).await;
        }
        // The breakpoints the agent asked for, before anything runs.
        for (path, line, condition) in breakpoints {
            session.st().breakpoints.entry(path).or_default().push(Breakpoint::new(line, condition));
        }
        let files: Vec<String> = session.st().breakpoints.keys().cloned().collect();
        for path in files {
            if let Err(e) = session.sync_file(&path).await {
                return fail(client, format!("couldn't set the breakpoints in {path}: {e}")).await;
            }
        }
        if session.capability("supportsConfigurationDoneRequest") {
            if let Err(e) = client.request("configurationDone", Value::Null, REQUEST_TIMEOUT).await {
                return fail(client, e.message).await;
            }
        }
        if let Err(e) = client.answer(request, launch, REQUEST_TIMEOUT).await {
            return fail(client, e.message).await;
        }
        {
            let mut st = session.st();
            if st.status == Status::Launching {
                st.status = Status::Running;
            }
        }
        // A program stopped at its start is the usual end of a launch: wait for it, then say where. An attach finds a program that is already
        // running, and does not wait for a stop that may never come.
        if request == "launch" {
            session.wait_until(INITIAL_STOP_WAIT, |st| matches!(st.status, Status::Stopped | Status::Terminated)).await;
        }
        if session.status() == Status::Stopped {
            session.fetch_top_frame().await;
        }
        Ok(session)
    }
}
