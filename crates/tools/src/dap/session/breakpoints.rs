//! Part of `session.rs`.

use super::*;

impl Session {
    /// Send the whole breakpoint list for one file (DAP replaces a file's list each time) and take the verdicts from the answer.
    pub(super) async fn sync_file(&self, path: &str) -> Result<Vec<Breakpoint>, String> {
        let wanted = self.st().breakpoints.get(path).cloned().unwrap_or_default();
        let items: Vec<Value> = wanted.iter().map(|b| b.item()).collect();
        let body = self.send_all("setBreakpoints", json!({ "source": { "path": path }, "breakpoints": items }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let answered = body.get("breakpoints").and_then(|b| b.as_array()).cloned().unwrap_or_default();
        let mut st = self.st();
        if let Some(list) = st.breakpoints.get_mut(path) {
            for (bp, said) in list.iter_mut().zip(answered.iter()) {
                bp.id = said.get("id").and_then(|i| i.as_i64());
                bp.verified = said.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
                bp.message = s(said, "message");
                let line = said.get("line").and_then(|l| l.as_u64()).map(|l| l as u32);
                bp.actual_line = line.filter(|l| *l != bp.line);
            }
            let out = list.clone();
            if out.is_empty() {
                st.breakpoints.remove(path);
            }
            return Ok(out);
        }
        Ok(Vec::new())
    }

    /// Add (or change the condition of) a breakpoint in a file. Returns the file's breakpoints.
    pub async fn set_breakpoint(&self, path: &str, line: u32, condition: Option<String>) -> Result<Vec<Breakpoint>, String> {
        self.set_breakpoint_with(path, line, BpOpts { condition, ..Default::default() }).await
    }

    /// A breakpoint with a hit count or a log message as well, for adapters that offer them.
    pub async fn set_breakpoint_with(&self, path: &str, line: u32, opts: BpOpts) -> Result<Vec<Breakpoint>, String> {
        if opts.hit_condition.is_some() {
            self.need("supportsHitConditionalBreakpoints", "hit conditions on breakpoints")?;
        }
        if opts.log_message.is_some() {
            self.need("supportsLogPoints", "log points")?;
        }
        {
            let mut st = self.st();
            let list = st.breakpoints.entry(path.to_string()).or_default();
            list.retain(|b| b.line != line);
            let mut bp = Breakpoint::new(line, opts.condition);
            bp.hit_condition = opts.hit_condition;
            bp.log_message = opts.log_message;
            list.push(bp);
            list.sort_by_key(|b| b.line);
        }
        self.sync_file(path).await
    }

    pub async fn remove_breakpoint(&self, path: &str, line: u32) -> Result<Vec<Breakpoint>, String> {
        {
            let mut st = self.st();
            let Some(list) = st.breakpoints.get_mut(path) else { return Err(format!("no breakpoint is set in {path}")) };
            let before = list.len();
            list.retain(|b| b.line != line);
            if list.len() == before {
                return Err(format!("no breakpoint is set at {path}:{line}"));
            }
        }
        self.sync_file(path).await
    }

    pub(super) async fn sync_functions(&self) -> Result<Vec<FunctionBreakpoint>, String> {
        if !self.capability("supportsFunctionBreakpoints") {
            return Err("this debug adapter does not support function breakpoints".into());
        }
        let wanted = self.st().functions.clone();
        let items: Vec<Value> = wanted.iter().map(|f| if let Some(c) = &f.condition { json!({ "name": f.name, "condition": c }) } else { json!({ "name": f.name }) }).collect();
        let body = self.send_all("setFunctionBreakpoints", json!({ "breakpoints": items }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let answered = body.get("breakpoints").and_then(|b| b.as_array()).cloned().unwrap_or_default();
        let mut st = self.st();
        for (f, said) in st.functions.iter_mut().zip(answered.iter()) {
            f.id = said.get("id").and_then(|i| i.as_i64());
            f.verified = said.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
            f.message = s(said, "message");
        }
        Ok(st.functions.clone())
    }

    pub async fn set_function_breakpoint(&self, name: &str, condition: Option<String>) -> Result<Vec<FunctionBreakpoint>, String> {
        {
            let mut st = self.st();
            st.functions.retain(|f| f.name != name);
            st.functions.push(FunctionBreakpoint { name: name.to_string(), condition, id: None, verified: false, message: None });
        }
        self.sync_functions().await
    }

    pub async fn remove_function_breakpoint(&self, name: &str) -> Result<Vec<FunctionBreakpoint>, String> {
        {
            let mut st = self.st();
            let before = st.functions.len();
            st.functions.retain(|f| f.name != name);
            if st.functions.len() == before {
                return Err(format!("no function breakpoint is set on {name}"));
            }
        }
        self.sync_functions().await
    }

    /// Break on exceptions: `filters` are the adapter's own ids (`raised`, `uncaught`, ...), listed in its capabilities.
    pub async fn set_exception_breakpoints(&self, filters: Vec<String>) -> Result<(), String> {
        self.st().exception_filters = filters.clone();
        let offered: Vec<String> = self.caps.lock().unwrap_or_else(|e| e.into_inner()).get("exceptionBreakpointFilters").and_then(|f| f.as_array()).map(|a| a.iter().filter_map(|f| s(f, "filter")).collect()).unwrap_or_default();
        if offered.is_empty() {
            return Err("this debug adapter offers no exception breakpoints".into());
        }
        if let Some(bad) = filters.iter().find(|f| !offered.contains(f)) {
            return Err(format!("'{bad}' is not one of this adapter's exception filters: {}", offered.join(", ")));
        }
        self.send_all("setExceptionBreakpoints", json!({ "filters": filters }), REQUEST_TIMEOUT).await.map(|_| ()).map_err(|e| e.message)
    }

    pub fn exception_filters(&self) -> Vec<(String, String)> {
        self.caps.lock().unwrap_or_else(|e| e.into_inner()).get("exceptionBreakpointFilters").and_then(|f| f.as_array()).map(|a| a.iter().filter_map(|f| Some((s(f, "filter")?, s(f, "label").unwrap_or_default()))).collect()).unwrap_or_default()
    }

    // ── Running ──────────────────────────────────────────────────────────────
}
