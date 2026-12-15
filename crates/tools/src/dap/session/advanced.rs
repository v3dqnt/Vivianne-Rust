//! Part of `session.rs`.

use super::*;

impl Session {
    /// An error naming what the adapter lacks, unless it advertises `capability`.
    pub(super) fn need(&self, capability: &str, what: &str) -> Result<(), String> {
        if self.capability(capability) {
            Ok(())
        } else {
            Err(format!("this debug adapter does not support {what}"))
        }
    }

    /// Read the top frame of the current stop again if it was dropped (an `invalidated` event) or never fetched.
    pub async fn refresh_stop(&self) {
        self.fetch_top_frame().await;
    }

    // ── instruction and data breakpoints ──

    pub(super) async fn sync_instructions(&self) -> Result<Vec<InstructionBreakpoint>, String> {
        self.need("supportsInstructionBreakpoints", "instruction breakpoints")?;
        let wanted = self.st().instructions.clone();
        let body = self.send_all("setInstructionBreakpoints", json!({ "breakpoints": wanted.iter().map(instruction_item).collect::<Vec<_>>() }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let answered = body.get("breakpoints").and_then(|b| b.as_array()).cloned().unwrap_or_default();
        let mut st = self.st();
        for (b, said) in st.instructions.iter_mut().zip(answered.iter()) {
            b.id = said.get("id").and_then(|i| i.as_i64());
            b.verified = said.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
            b.message = s(said, "message");
        }
        Ok(st.instructions.clone())
    }

    pub async fn set_instruction_breakpoint(&self, reference: &str, offset: Option<i64>, condition: Option<String>, hit_condition: Option<String>) -> Result<Vec<InstructionBreakpoint>, String> {
        self.require_live()?;
        self.need("supportsInstructionBreakpoints", "instruction breakpoints")?;
        {
            let mut st = self.st();
            st.instructions.retain(|b| !(b.reference == reference && b.offset == offset));
            st.instructions.push(InstructionBreakpoint { reference: reference.to_string(), offset, condition, hit_condition, id: None, verified: false, message: None });
        }
        self.sync_instructions().await
    }

    pub async fn remove_instruction_breakpoint(&self, reference: &str, offset: Option<i64>) -> Result<Vec<InstructionBreakpoint>, String> {
        self.require_live()?;
        {
            let mut st = self.st();
            let before = st.instructions.len();
            st.instructions.retain(|b| !(b.reference == reference && b.offset == offset));
            if st.instructions.len() == before {
                return Err(format!("no instruction breakpoint is set at {reference}"));
            }
        }
        self.sync_instructions().await
    }

    pub fn instruction_breakpoints(&self) -> Vec<InstructionBreakpoint> {
        self.st().instructions.clone()
    }

    /// Whether a variable can be watched, and what the adapter calls it (`dataId`).
    pub async fn data_breakpoint_info(&self, name: &str, variables_reference: Option<i64>, frame_id: Option<i64>) -> Result<DataInfo, String> {
        self.require_live()?;
        self.need("supportsDataBreakpoints", "data breakpoints")?;
        let mut args = json!({ "name": name });
        if let Some(r) = variables_reference {
            args["variablesReference"] = json!(r);
        }
        if let Some(f) = frame_id.or_else(|| self.frame_or_top(None).ok()) {
            args["frameId"] = json!(f);
        }
        let body = self.client().request("dataBreakpointInfo", args, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(DataInfo {
            data_id: body.get("dataId").and_then(|d| d.as_str()).map(String::from),
            description: s(&body, "description").unwrap_or_default(),
            access_types: body.get("accessTypes").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
        })
    }

    pub(super) async fn sync_data(&self) -> Result<Vec<DataBreakpoint>, String> {
        let wanted = self.st().data.clone();
        let body = self.send_all("setDataBreakpoints", json!({ "breakpoints": wanted.iter().map(data_item).collect::<Vec<_>>() }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let answered = body.get("breakpoints").and_then(|b| b.as_array()).cloned().unwrap_or_default();
        let mut st = self.st();
        for (b, said) in st.data.iter_mut().zip(answered.iter()) {
            b.id = said.get("id").and_then(|i| i.as_i64());
            b.verified = said.get("verified").and_then(|v| v.as_bool()).unwrap_or(false);
            b.message = s(said, "message");
        }
        Ok(st.data.clone())
    }

    pub async fn set_data_breakpoint(&self, data_id: &str, access_type: Option<String>, condition: Option<String>, hit_condition: Option<String>) -> Result<Vec<DataBreakpoint>, String> {
        self.require_live()?;
        self.need("supportsDataBreakpoints", "data breakpoints")?;
        {
            let mut st = self.st();
            st.data.retain(|b| b.data_id != data_id);
            st.data.push(DataBreakpoint { data_id: data_id.to_string(), access_type, condition, hit_condition, id: None, verified: false, message: None });
        }
        self.sync_data().await
    }

    pub async fn remove_data_breakpoint(&self, data_id: &str) -> Result<Vec<DataBreakpoint>, String> {
        self.require_live()?;
        {
            let mut st = self.st();
            let before = st.data.len();
            st.data.retain(|b| b.data_id != data_id);
            if st.data.len() == before {
                return Err("no data breakpoint has that data_id".into());
            }
        }
        self.sync_data().await
    }

    pub fn data_breakpoints(&self) -> Vec<DataBreakpoint> {
        self.st().data.clone()
    }

    // ── what stopped it, and moving the program ──

    /// Why the program stopped, when it stopped on an exception.
    pub async fn exception_info(&self) -> Result<ExceptionInfo, String> {
        self.require_live()?;
        self.need("supportsExceptionInfoRequest", "exception details")?;
        let thread = self.current_stop().map(|s| s.thread_id).ok_or("the program is not stopped")?;
        let body = self.client().request("exceptionInfo", json!({ "threadId": thread }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let mut detail = Vec::new();
        for (label, pointer) in [("message", "/details/message"), ("type", "/details/typeName"), ("stack", "/details/stackTrace")] {
            if let Some(t) = body.pointer(pointer).and_then(|v| v.as_str()).filter(|t| !t.is_empty()) {
                detail.push(format!("{label}: {t}"));
            }
        }
        Ok(ExceptionInfo { id: s(&body, "exceptionId").unwrap_or_default(), description: s(&body, "description"), break_mode: s(&body, "breakMode").unwrap_or_default(), detail: detail.join("\n") })
    }

    /// Start the program again under the same session, when the adapter can. Waits for it to stop or end like a step does.
    pub async fn restart(&self, wait: Duration) -> Result<Outcome, String> {
        self.require_live()?;
        self.need("supportsRestartRequest", "restarting (end the session and launch again)")?;
        {
            let mut st = self.st();
            st.stop = None;
            st.status = Status::Running;
            st.exit_code = None;
        }
        self.client().request("restart", json!({}), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(self.outcome(wait).await)
    }

    /// Continue from another line of the same file, skipping what is between (the program's state is not undone).
    pub async fn goto(&self, path: &str, line: u32, wait: Duration) -> Result<Outcome, String> {
        self.require_live()?;
        self.need("supportsGotoTargetsRequest", "jumping to a line")?;
        let thread = self.current_stop().map(|s| s.thread_id).ok_or("the program is not stopped")?;
        let targets = self.client().request("gotoTargets", json!({ "source": { "path": path }, "line": line }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let id = targets.get("targets").and_then(|t| t.as_array()).and_then(|t| t.first()).and_then(|t| t.get("id")).and_then(|i| i.as_i64()).ok_or_else(|| format!("the adapter offers no place to jump to at {path}:{line}"))?;
        {
            let mut st = self.st();
            st.stop = None;
            st.status = Status::Running;
        }
        self.client().request("goto", json!({ "threadId": thread, "targetId": id }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(self.outcome(wait).await)
    }

    /// What could be typed at `column` (1-based) of `text` in the frame, for the adapter's expression language.
    pub async fn completions(&self, text: &str, column: i64, frame_id: Option<i64>) -> Result<Vec<String>, String> {
        self.require_live()?;
        self.need("supportsCompletionsRequest", "completions")?;
        let mut args = json!({ "text": text, "column": column });
        if let Ok(f) = self.frame_or_top(frame_id) {
            args["frameId"] = json!(f);
        }
        let body = self.client().request("completions", args, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(body.get("targets").and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|t| s(t, "text").or_else(|| s(t, "label"))).take(MAX_COMPLETIONS).collect()).unwrap_or_default())
    }

    // ── the program's modules, sources, instructions and memory ──

    pub async fn modules(&self, start: i64, count: i64) -> Result<(Vec<Module>, i64), String> {
        self.require_live()?;
        self.need("supportsModulesRequest", "listing modules")?;
        let body = self.client().request("modules", json!({ "startModule": start.max(0), "moduleCount": count.clamp(1, MAX_MODULES) }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let list: Vec<Module> = body
            .get("modules")
            .and_then(|m| m.as_array())
            .map(|a| a.iter().map(|m| Module { id: m.get("id").map(|i| i.as_str().map(String::from).unwrap_or_else(|| i.to_string())).unwrap_or_default(), name: s(m, "name").unwrap_or_default(), path: s(m, "path") }).collect())
            .unwrap_or_default();
        let total = body.get("totalModules").and_then(|t| t.as_i64()).unwrap_or(list.len() as i64);
        Ok((list, total))
    }

    pub async fn loaded_sources(&self) -> Result<(Vec<String>, usize), String> {
        self.require_live()?;
        self.need("supportsLoadedSourcesRequest", "listing loaded sources")?;
        let body = self.client().request("loadedSources", json!({}), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let all: Vec<String> = body.get("sources").and_then(|m| m.as_array()).map(|a| a.iter().filter_map(|x| s(x, "path").or_else(|| s(x, "name"))).collect()).unwrap_or_default();
        let total = all.len();
        Ok((all.into_iter().take(MAX_SOURCES).collect(), total))
    }

    /// Disassemble `count` instructions from `reference` (else the top frame's instruction).
    pub async fn disassemble(&self, reference: Option<&str>, offset: i64, instruction_offset: i64, count: i64, resolve_symbols: bool) -> Result<Vec<Instruction>, String> {
        self.require_live()?;
        self.need("supportsDisassembleRequest", "disassembly")?;
        let reference = match reference {
            Some(r) => r.to_string(),
            None => {
                self.fetch_top_frame().await;
                self.current_stop().and_then(|s| s.frame).and_then(|f| f.ip).ok_or("give a 'memory_reference': the program is not stopped, or the adapter does not say where")?
            }
        };
        let body = self
            .client()
            .request("disassemble", json!({ "memoryReference": reference, "offset": offset, "instructionOffset": instruction_offset, "instructionCount": count.clamp(1, MAX_INSTRUCTIONS), "resolveSymbols": resolve_symbols }), REQUEST_TIMEOUT)
            .await
            .map_err(|e| e.message)?;
        Ok(body
            .get("instructions")
            .and_then(|i| i.as_array())
            .map(|a| {
                a.iter()
                    .map(|i| Instruction {
                        address: s(i, "address").unwrap_or_default(),
                        bytes: s(i, "instructionBytes"),
                        text: s(i, "instruction").unwrap_or_default(),
                        symbol: s(i, "symbol"),
                        location: i.pointer("/location/path").and_then(|p| p.as_str()).map(|p| format!("{p}{}", i.get("line").and_then(|l| l.as_i64()).map(|l| format!(":{l}")).unwrap_or_default())),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Read `count` bytes (at most `MAX_MEMORY_BYTES`) at `reference` + `offset`. Returns the address, the bytes, and how many could not be read.
    pub async fn read_memory(&self, reference: &str, offset: i64, count: i64) -> Result<(String, Vec<u8>, i64), String> {
        use base64::Engine;
        self.require_live()?;
        self.need("supportsReadMemoryRequest", "reading memory")?;
        let body = self.client().request("readMemory", json!({ "memoryReference": reference, "offset": offset, "count": count.clamp(1, MAX_MEMORY_BYTES) }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        let bytes = match body.get("data").and_then(|d| d.as_str()) {
            Some(d) => base64::engine::general_purpose::STANDARD.decode(d).map_err(|e| format!("the adapter's memory data was not base64: {e}"))?,
            None => Vec::new(),
        };
        Ok((s(&body, "address").unwrap_or_else(|| reference.to_string()), bytes, body.get("unreadableBytes").and_then(|u| u.as_i64()).unwrap_or(0)))
    }

    /// Write `data` (base64) at `reference` + `offset`. Returns how many bytes were written.
    pub async fn write_memory(&self, reference: &str, offset: i64, data_base64: &str, allow_partial: bool) -> Result<i64, String> {
        use base64::Engine;
        self.require_live()?;
        self.need("supportsWriteMemoryRequest", "writing memory")?;
        let n = base64::engine::general_purpose::STANDARD.decode(data_base64).map_err(|e| format!("'data' is not base64: {e}"))?.len();
        if n as i64 > MAX_MEMORY_BYTES {
            return Err(format!("at most {MAX_MEMORY_BYTES} bytes at a time"));
        }
        let body = self.client().request("writeMemory", json!({ "memoryReference": reference, "offset": offset, "data": data_base64, "allowPartial": allow_partial }), REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(body.get("bytesWritten").and_then(|b| b.as_i64()).unwrap_or(n as i64))
    }

    /// Any request the adapter understands, for what has no action of its own. The reply is returned as JSON text, capped.
    pub async fn custom_request(&self, command: &str, arguments: Value) -> Result<String, String> {
        self.require_live()?;
        let body = self.client().request(command, arguments, REQUEST_TIMEOUT).await.map_err(|e| e.message)?;
        Ok(serde_json::to_string_pretty(&body).unwrap_or_default())
    }
}
