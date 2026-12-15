//! The Terminal panel, one object per shell.

use std::path::PathBuf;

use napi::{Env, JsFunction, Result};
use napi_derive::napi;
use serde::Deserialize;
use tokio::sync::mpsc::unbounded_channel;
use vivianne_host::panels::terminal::{Terminal, keys::Press};

use crate::chat::{failed, json, listener};

#[allow(clippy::struct_field_names)]
#[derive(Deserialize)]
struct Key {
    key: String,
    text: Option<String>,
    ctrl: bool,
    alt: bool,
    shift: bool,
}

#[napi]
#[derive(Debug)]
pub struct TerminalHandle {
    terminal: Terminal,
}

/// A shell in `dir`, running `command` first when there is one.
#[napi(
    catch_unwind,
    ts_args_type = "dir: string, columns: number, lines: number, command: string | null, onUpdates: (json: string) => void"
)]
#[allow(clippy::needless_pass_by_value, dead_code)]
pub fn open_terminal(
    env: Env,
    dir: String,
    columns: u16,
    lines: u16,
    command: Option<String>,
    on_updates: JsFunction,
) -> Result<TerminalHandle> {
    let runtime = crate::runtime()?;
    let dir = PathBuf::from(dir);
    if !dir.is_dir() {
        return Err(failed(format!("not a folder: {}", dir.display())));
    }
    let (tx, rx) = unbounded_channel();
    let terminal = Terminal::open(
        runtime.handle(),
        &dir,
        (columns, lines),
        command.as_deref(),
        tx,
    )
    .map_err(failed)?;
    listener(env, &runtime, on_updates, rx, |_| {})?;
    Ok(TerminalHandle { terminal })
}

#[napi]
impl TerminalHandle {
    #[allow(clippy::needless_pass_by_value)]
    /// A key press as JSON: `{key, text, ctrl, alt, shift}`. `false` when it means nothing to a terminal.
    #[napi(catch_unwind)]
    pub fn press(&self, key: String) -> Result<bool> {
        let key: Key = serde_json::from_str(&key)
            .map_err(|_| failed("That is not a key press.".to_owned()))?;
        Ok(self.terminal.press(&Press {
            key: &key.key,
            text: key.text.as_deref(),
            ctrl: key.ctrl,
            alt: key.alt,
            shift: key.shift,
        }))
    }

    #[napi(catch_unwind)]
    pub fn resize(&self, columns: u16, lines: u16) {
        self.terminal.resize(columns, lines);
    }

    /// Positive goes toward older lines.
    #[napi(catch_unwind)]
    pub fn scroll(&self, lines: i32) {
        self.terminal.scroll(lines);
    }

    #[napi(catch_unwind)]
    pub fn lines(&self) -> Result<String> {
        json(&self.terminal.lines())
    }

    #[napi(catch_unwind)]
    #[must_use]
    pub fn ended(&self) -> bool {
        self.terminal.ended()
    }

    #[napi(catch_unwind)]
    pub fn close(&self) {
        self.terminal.close();
    }
}
