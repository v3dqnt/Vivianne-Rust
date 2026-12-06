//! One terminal as an interface holds it: it answers the program by itself and says when to draw again.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::StreamExt as _;
use futures::channel::mpsc::UnboundedReceiver;
use serde::Serialize;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;

use super::keys::{Press, bytes_for};
use super::screen::{DEFAULT_BG, DEFAULT_FG, Rgb, Span, fold_line};
use super::session::{Session, Signal};

/// What changed since the interface last looked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Update {
    Redraw,
    Exited,
}

/// A piece of a screen line drawn in one style.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub text: String,
    /// `#rrggbb`; `None` is the interface's own text colour.
    pub fg: Option<String>,
    /// `#rrggbb`; `None` is the panel's own background.
    pub bg: Option<String>,
    pub bold: bool,
    pub underline: bool,
}

#[derive(Default)]
struct Shared {
    /// `None` once closed.
    session: Mutex<Option<Session>>,
    ended: AtomicBool,
}

impl Shared {
    fn session(&self) -> MutexGuard<'_, Option<Session>> {
        self.session.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct Terminal {
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Terminal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Terminal")
            .field("ended", &self.ended())
            .finish_non_exhaustive()
    }
}

impl Terminal {
    /// Starts the user's shell in `dir`, running `command` first when there is one. Closing or dropping the
    /// terminal ends the shell.
    pub fn open(
        runtime: &Handle,
        dir: &Path,
        (columns, lines): (u16, u16),
        command: Option<&str>,
        updates: UnboundedSender<Update>,
    ) -> Result<Self, String> {
        let (session, signals) = Session::start(dir, columns.max(2), lines.max(1), command)?;
        let shared = Arc::new(Shared::default());
        *shared.session() = Some(session);
        runtime.spawn(follow(Arc::downgrade(&shared), signals, updates));
        Ok(Self { shared })
    }

    /// Sends a key press to the program. `false` when the press means nothing to a terminal.
    pub fn press(&self, press: &Press<'_>) -> bool {
        let Some(bytes) = bytes_for(press) else {
            return false;
        };
        let session = self.shared.session();
        let Some(session) = session.as_ref() else {
            return false;
        };
        session.scroll_to_bottom();
        session.write(bytes);
        true
    }

    pub fn resize(&self, columns: u16, lines: u16) {
        if let Some(session) = self.shared.session().as_mut() {
            session.resize(columns, lines);
        }
    }

    /// Scrolls back through output; positive goes toward older lines.
    pub fn scroll(&self, lines: i32) {
        if let Some(session) = self.shared.session().as_ref() {
            session.scroll(lines);
        }
    }

    /// The visible screen, line by line.
    #[must_use]
    pub fn lines(&self) -> Vec<Vec<Run>> {
        let Some(screen) = self.shared.session().as_ref().map(Session::screen) else {
            return Vec::new();
        };
        screen
            .lines
            .iter()
            .map(|cells| {
                let (text, spans) = fold_line(cells);
                spans.iter().map(|span| run(&text, span)).collect()
            })
            .collect()
    }

    #[must_use]
    pub fn ended(&self) -> bool {
        self.shared.ended.load(Ordering::Relaxed)
    }

    pub fn close(&self) {
        self.shared.session().take();
    }
}

fn run(text: &str, span: &Span) -> Run {
    Run {
        text: text.get(span.range.clone()).unwrap_or_default().to_owned(),
        fg: (span.fg != DEFAULT_FG).then(|| hex(span.fg)),
        bg: span.bg.filter(|bg| *bg != DEFAULT_BG).map(hex),
        bold: span.bold,
        underline: span.underline,
    }
}

fn hex((r, g, b): Rgb) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Answers the program's queries and passes on what the interface should know.
async fn follow(
    shared: std::sync::Weak<Shared>,
    mut signals: UnboundedReceiver<Signal>,
    updates: UnboundedSender<Update>,
) {
    while let Some(signal) = signals.next().await {
        let Some(shared) = shared.upgrade() else {
            break;
        };
        let update = match signal {
            Signal::Redraw => Update::Redraw,
            Signal::Reply(text) => {
                if let Some(session) = shared.session().as_ref() {
                    session.write(text.into_bytes());
                }
                continue;
            }
            Signal::Exited => {
                shared.ended.store(true, Ordering::Relaxed);
                Update::Exited
            }
        };
        if updates.send(update).is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn what_a_command_prints_reaches_the_screen_until_the_terminal_is_closed() {
        let dir = std::env::temp_dir();
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let terminal = Terminal::open(
            &Handle::current(),
            &dir,
            (80, 24),
            Some("echo viv-terminal-ok"),
            tx,
        )
        .expect("a shell");
        let shown = |terminal: &Terminal| {
            terminal.lines().iter().any(|line| {
                line.iter()
                    .map(|run| run.text.as_str())
                    .collect::<String>()
                    .contains("viv-terminal-ok")
            })
        };
        tokio::time::timeout(Duration::from_secs(60), async {
            while !shown(&terminal) {
                rx.recv().await.expect("the shell stays open");
            }
        })
        .await
        .expect("the command's output");
        terminal.close();
        assert!(terminal.lines().is_empty());
    }
}
