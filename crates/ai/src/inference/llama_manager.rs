//! `llama-server` subprocess lifecycle manager.
//!
//! Manages one or more `llama-server` instances configured by the user in
//! Settings → Local Models → llama.cpp GGUF. Each instance holds the child
//! process handle so `stop()` can kill it — no process leaks.
//!
//! The stop signal uses `Arc<AtomicBool>` instead of `oneshot` to avoid
//! pinning issues inside `tokio::spawn` + `tokio::select!`.

use crate::events::Events;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncBufReadExt;
use tokio::process::Child;

mod config;
pub use config::*;

mod args;
pub(crate) use args::llama_cpp_args;

/// How many trailing stderr lines to keep per instance. llama.cpp is chatty at
/// load time; the last few lines are where the actual failure appears.
const STDERR_TAIL_LINES: usize = 40;

/// How long a starting server gets to answer its health check.
const STARTUP_TIMEOUT_SECS: u32 = 120;

/// The UI's "offload everything" value for `ngl`. Passing it literally
/// disables llama.cpp's `--fit` (which only adjusts arguments the user left
/// unset), so a model plus context that doesn't fit in VRAM fails to load or
/// spills unpredictably instead of being fitted layer by layer — and a MoE
/// model never gets its experts moved to the CPU. Treated as "unset".
pub const NGL_ALL: u32 = 999;
const DEFAULT_KV_CACHE_TYPE: &str = "q8_0";
const DEFAULT_CACHE_REUSE: u32 = 256;
const DEFAULT_SPECULATIVE: &str = "ngram-mod";
const DEFAULT_CACHE_RAM_MIB: i32 = 2048;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum LlamaStatus {
    Starting,
    Running,
    Crashed(String),
    Stopped,
}

/// Runtime state of one llama-server instance.
struct LlamaInstance {
    config: LlamaProcessConfig,
    status: LlamaStatus,
    /// Atomic flag shared with the health-check task — set to true on stop.
    stop_flag: Arc<AtomicBool>,
    /// The child process handle — used by `stop()` to kill the process.
    child: Option<Child>,
}

/// Thread-safe process manager.
pub struct LlamaManager {
    instances: Mutex<HashMap<String, LlamaInstance>>,
}

impl LlamaManager {
    pub fn new() -> Self {
        Self {
            instances: Mutex::new(HashMap::new()),
        }
    }

    /// Register a config without starting the process — used during initial
    /// sync from settings on app load.
    pub fn register(&self, config: LlamaProcessConfig) {
        let mut map = self.instances.lock().expect("llama manager lock");
        map.entry(config.id.clone())
            .or_insert_with(|| LlamaInstance {
                config,
                status: LlamaStatus::Stopped,
                stop_flag: Arc::new(AtomicBool::new(false)),
                child: None,
            });
    }

    /// Start (or restart) a llama-server process for the given id.
    pub async fn start(&self, id: &str, app: &Events) -> Result<LlamaStatus, String> {
        // Stop any running instance first (async kill)
        self.kill_internal(id).await;

        let config = {
            let mut map = self.instances.lock().expect("llama manager lock");
            let existing = map.get_mut(id).ok_or_else(|| {
                format!("No llama endpoint registered with id '{id}'. Add it in Settings → Local Models first.")
            })?;
            existing.status = LlamaStatus::Starting;
            existing.config.clone()
        };

        // Build the server command — both engines take a GGUF file and expose
        // an OpenAI-compatible /v1 API, but the binary name, flag spellings,
        // and subcommand shape differ.
        let (binary, install_hint): (&str, &str) = match config.engine {
            LocalEngine::LlamaCpp => (
                if cfg!(windows) { "llama-server.exe" } else { "llama-server" },
                "Make sure 'llama-server' is installed and available on your PATH. Download from https://github.com/ggml-org/llama.cpp",
            ),
            LocalEngine::MistralRs => (
                if cfg!(windows) { "mistralrs.exe" } else { "mistralrs" },
                "Make sure 'mistralrs' is installed and available on your PATH. Install from https://github.com/EricLBuehler/mistral.rs",
            ),
        };

        let installed = match config.engine {
            LocalEngine::LlamaCpp => super::local_models::installed_server(),
            LocalEngine::MistralRs => None,
        };
        let mut cmd = match &installed {
            Some(path) => tokio::process::Command::new(path),
            None => tokio::process::Command::new(binary),
        };

        match config.engine {
            LocalEngine::LlamaCpp => {
                cmd.args(llama_cpp_args(&config));
            }
            LocalEngine::MistralRs => {
                cmd.args([
                    "serve",
                    "-f",
                    &config.model_path,
                    "-p",
                    &config.port.to_string(),
                    "--host",
                    "127.0.0.1",
                    "--max-seq-len",
                    &config.ctx_size.to_string(),
                ]);
                // 0 = let mistral.rs auto-select CPU/GPU on its own; a
                // nonzero value pins that many layers to the first device,
                // matching llama.cpp's `-ngl` semantic closely enough to
                // reuse the same UI field.
                if config.ngl > 0 {
                    cmd.args(["-n", &format!("0:{}", config.ngl)]);
                }
            }
        }

        // stderr was piped to null, so a model that failed to load, a flag the
        // build rejected, or an out-of-VRAM abort all surfaced as the same
        // generic "didn't become ready within 30s". Capture it instead and put
        // the tail in the crash status.
        cmd.stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .stdin(std::process::Stdio::null());

        #[cfg(windows)]
        {
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let err_msg = format!("Failed to launch {binary}: {e}. {install_hint}");
                let mut map = self.instances.lock().expect("llama manager lock");
                if let Some(inst) = map.get_mut(id) {
                    inst.status = LlamaStatus::Crashed(err_msg.clone());
                }
                return Err(err_msg);
            }
        };

        // Drain stderr into a bounded tail. This is not optional bookkeeping:
        // with `Stdio::piped()` and nothing reading it, the pipe buffer fills
        // and llama-server blocks forever inside its own logging.
        let mut child = child;
        let stderr_tail: Arc<Mutex<std::collections::VecDeque<String>>> = Arc::new(Mutex::new(
            std::collections::VecDeque::with_capacity(STDERR_TAIL_LINES),
        ));
        if let Some(pipe) = child.stderr.take() {
            let tail = stderr_tail.clone();
            tokio::spawn(async move {
                let mut lines = tokio::io::BufReader::new(pipe).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    if let Ok(mut buf) = tail.lock() {
                        if buf.len() == STDERR_TAIL_LINES {
                            buf.pop_front();
                        }
                        buf.push_back(line);
                    }
                }
            });
        }

        // Create a stop flag for this instance and store child + flag
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_clone = stop_flag.clone();
        {
            let mut map = self.instances.lock().expect("llama manager lock");
            if let Some(inst) = map.get_mut(id) {
                inst.stop_flag = stop_flag;
                inst.child = Some(child);
            }
        }

        // Background health-check + wait loop. Checks the AtomicBool stop flag
        // before each iteration — no pinning needed.
        let app_clone = app.clone();
        let id_clone = id.to_string();
        let port = config.port;
        let engine = config.engine;
        let stderr_tail_for_monitor = stderr_tail.clone();
        tokio::spawn(async move {
            let health_url = match engine {
                LocalEngine::LlamaCpp => format!("http://127.0.0.1:{port}/v1/models"),
                LocalEngine::MistralRs => format!("http://127.0.0.1:{port}/health"),
            };
            let client = reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(5))
                .build()
                .unwrap_or_default();

            // Phase 1: wait for the server to start responding. Generous,
            // because `--fit` probes device memory before loading and a
            // multi-GB GGUF off a cold disk can take a while — but a process
            // that has already exited is reported at once rather than after
            // the full window.
            let mut ready = false;
            for _ in 0..STARTUP_TIMEOUT_SECS {
                if stop_flag_clone.load(Ordering::SeqCst) {
                    ready = false;
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let exited = app_clone
                    .try_state::<Arc<LlamaManager>>()
                    .map(|m| {
                        let mut map = m.instances.lock().expect("llama manager lock");
                        map.get_mut(&id_clone)
                            .and_then(|i| i.child.as_mut())
                            .is_some_and(|c| matches!(c.try_wait(), Ok(Some(_))))
                    })
                    .unwrap_or(false);
                if exited {
                    break;
                }
                if client
                    .get(&health_url)
                    .send()
                    .await
                    .map(|r| r.status().is_success())
                    .unwrap_or(false)
                {
                    ready = true;
                    break;
                }
            }

            // Update status based on health-check result
            if let Some(manager) = app_clone.try_state::<Arc<LlamaManager>>() {
                let mut map = manager.instances.lock().expect("llama manager lock");
                if let Some(inst) = map.get_mut(&id_clone) {
                    if ready {
                        inst.status = LlamaStatus::Running;
                    } else if inst.status == LlamaStatus::Starting {
                        // The generic timeout said nothing about WHY. The
                        // real reason — a bad GGUF, a flag this build rejects,
                        // out of VRAM — is always in llama.cpp's own output.
                        let detail = stderr_tail_for_monitor
                            .lock()
                            .ok()
                            .map(|b| b.iter().cloned().collect::<Vec<_>>().join("\n"))
                            .filter(|t| !t.trim().is_empty())
                            .map(|t| format!("\n\nLast output from {binary}:\n{t}"))
                            .unwrap_or_default();
                        inst.status = LlamaStatus::Crashed(format!(
                            "{binary} exited or didn't become ready within {STARTUP_TIMEOUT_SECS}s — \
                             check that the model file is valid and {binary} can load it.{detail}"
                        ));
                    }
                }
            }
            let _ = app_clone.emit(
                "llama-status-changed",
                serde_json::json!({
                    "id": id_clone,
                    "status": if ready { "running" } else { "stopped" },
                }),
            );

            // Phase 2: if running, poll health every 10s for crash detection
            if ready {
                let mut consecutive_failures = 0u32;
                loop {
                    if stop_flag_clone.load(Ordering::SeqCst) {
                        // Clean stop requested
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(10)).await;
                    match client.get(&health_url).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            consecutive_failures = 0;
                        }
                        _ => {
                            consecutive_failures += 1;
                            if consecutive_failures >= 3 {
                                if let Some(manager) = app_clone.try_state::<Arc<LlamaManager>>() {
                                    let mut map =
                                        manager.instances.lock().expect("llama manager lock");
                                    if let Some(inst) = map.get_mut(&id_clone) {
                                        if inst.status == LlamaStatus::Running {
                                            inst.status = LlamaStatus::Crashed(format!(
                                                "{binary} process exited unexpectedly"
                                            ));
                                        }
                                    }
                                }
                                let _ = app_clone.emit(
                                    "llama-status-changed",
                                    serde_json::json!({
                                        "id": id_clone,
                                        "status": "crashed",
                                    }),
                                );
                                break;
                            }
                        }
                    }
                }
            }

            // Clean up: make sure the child process is reaped.
            if let Some(manager) = app_clone.try_state::<Arc<LlamaManager>>() {
                let child = {
                    let mut map = manager.instances.lock().expect("llama manager lock");
                    map.get_mut(&id_clone).and_then(|inst| inst.child.take())
                };
                if let Some(mut child) = child {
                    let _ = child.wait().await;
                }
            }
        });

        {
            let map = self.instances.lock().expect("llama manager lock");
            let status = map
                .get(id)
                .map(|i| i.status.clone())
                .unwrap_or(LlamaStatus::Starting);
            let _ = app.emit(
                "llama-status-changed",
                serde_json::json!({
                    "id": id,
                    "status": "starting",
                }),
            );
            Ok(status)
        }
    }

    /// Stop a running llama-server instance: flags the health-check loop to
    /// stop, kills the child process, and reaps the exit status.
    pub async fn stop(&self, id: &str) -> Result<LlamaStatus, String> {
        // Extract child under the lock, then drop the guard before .await
        let child_opt = {
            let mut map = self.instances.lock().expect("llama manager lock");
            let inst = map
                .get_mut(id)
                .ok_or_else(|| format!("No llama endpoint registered with id '{id}'."))?;
            inst.stop_flag.store(true, Ordering::SeqCst);
            let child = inst.child.take();
            inst.status = LlamaStatus::Stopped;
            child
        };

        // Kill the child process (lock is dropped, safe to .await)
        if let Some(mut child) = child_opt {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }

        Ok(LlamaStatus::Stopped)
    }

    /// Kill every running llama-server instance. Called on app exit — without
    /// it, a locally-running model kept holding its RAM/GPU allocation as an
    /// orphaned process after the app quit.
    pub async fn stop_all(&self) {
        let ids: Vec<String> = self
            .instances
            .lock()
            .expect("llama manager lock")
            .keys()
            .cloned()
            .collect();
        for id in ids {
            let _ = self.stop(&id).await;
        }
    }

    /// Internal helper: async kill (used within start to stop any running instance).
    async fn kill_internal(&self, id: &str) {
        let mut map = self.instances.lock().expect("llama manager lock");
        if let Some(inst) = map.get_mut(id) {
            inst.stop_flag.store(true, Ordering::SeqCst);
            if let Some(mut child) = inst.child.take() {
                // Spawn fire-and-forget so start() isn't blocked by the wait
                tokio::spawn(async move {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                });
            }
            inst.status = LlamaStatus::Stopped;
        }
    }

    /// Get the current status of a single instance.
    pub fn status(&self, id: &str) -> Option<LlamaStatus> {
        let map = self.instances.lock().expect("llama manager lock");
        map.get(id).map(|i| i.status.clone())
    }

    /// List all registered instances with their config and status.
    pub fn list(&self) -> Vec<serde_json::Value> {
        let map = self.instances.lock().expect("llama manager lock");
        map.values()
            .map(|i| {
                serde_json::json!({
                    "id": i.config.id,
                    "name": i.config.name,
                    "modelPath": i.config.model_path,
                    "port": i.config.port,
                    "ngl": i.config.ngl,
                    "ctxSize": i.config.ctx_size,
                    "autoStart": i.config.auto_start,
                    "engine": i.config.engine,
                    // Without this the frontend never saw an endpoint's
                    // tuning: the edit dialog opened blank, and the next save
                    // (which persists what this list returns) wiped it.
                    "tuning": i.config.tuning,
                    "status": i.status,
                })
            })
            .collect()
    }

    /// Remove a registered instance — caller should stop() first.
    pub fn remove(&self, id: &str) {
        let mut map = self.instances.lock().expect("llama manager lock");
        map.remove(id);
    }
}

impl Default for LlamaManager {
    fn default() -> Self {
        Self::new()
    }
}

// ── Entry points the app calls ──────────────────────────────────────────────

/// Start a llama-server instance for the given endpoint id.
pub async fn cmd_llama_start(
    id: String,
    app: &Events,
    manager: &Arc<LlamaManager>,
) -> Result<serde_json::Value, String> {
    let status = manager.start(&id, app).await?;
    Ok(serde_json::json!({ "status": status }))
}

/// Stop a running llama-server instance (kills the child process).
pub async fn cmd_llama_stop(
    id: String,
    manager: &Arc<LlamaManager>,
) -> Result<serde_json::Value, String> {
    let status = manager.stop(&id).await?;
    Ok(serde_json::json!({ "status": status }))
}

/// Get the current status of one llama instance.
pub async fn cmd_llama_status(
    id: String,
    manager: &Arc<LlamaManager>,
) -> Result<serde_json::Value, String> {
    match manager.status(&id) {
        Some(status) => Ok(serde_json::json!({ "status": status })),
        None => Err(format!("No llama endpoint registered with id '{id}'.")),
    }
}

/// List all registered llama instances with their config and current status.
pub async fn cmd_llama_list(manager: &Arc<LlamaManager>) -> Result<Vec<serde_json::Value>, String> {
    Ok(manager.list())
}

/// Register a llama process config (used during initial sync from settings).
/// Does NOT auto-start — call `cmd_llama_start` separately.
pub async fn cmd_llama_register(
    config: LlamaProcessConfig,
    manager: &Arc<LlamaManager>,
) -> Result<(), String> {
    manager.register(config);
    Ok(())
}

/// Unregister a llama instance (stops it first, then removes).
pub async fn cmd_llama_unregister(id: String, manager: &Arc<LlamaManager>) -> Result<(), String> {
    manager.stop(&id).await?;
    manager.remove(&id);
    Ok(())
}

#[cfg(test)]
#[path = "llama_manager_tests.rs"]
mod tests;
