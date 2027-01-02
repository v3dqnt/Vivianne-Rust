//! What runs behind the command bar: a request from the box is done on a thread of its own, its questions are put
//! to the person in the bar, and the answer comes back to the bar. The window is behind `Surface`, so this is tested
//! without one.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use vivianne_tools::screen::{Ask, Event, Surface};

/// Does one request. It may ask the person through `ask`.
pub type Run = Arc<dyn Fn(&str, &mut dyn Ask) -> Result<String, String> + Send + Sync>;

enum Msg {
    Event(Event),
    Done(Result<String, String>),
    Closed,
}

/// Puts the worker's questions to the person in the bar and waits for the answer, or for Stop.
struct BarAsk {
    surface: Arc<dyn Surface>,
    answers: Receiver<bool>,
    stop: Arc<AtomicBool>,
}

impl Ask for BarAsk {
    fn ask(&mut self, what: &str, hand: bool) -> bool {
        if self.stop.load(Ordering::SeqCst) {
            return false;
        }
        self.surface.ask(what, hand);
        loop {
            if self.stop.load(Ordering::SeqCst) {
                return false;
            }
            match self.answers.recv_timeout(Duration::from_millis(50)) {
                Ok(answer) => return answer,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return false,
            }
        }
    }
}

/// Serves the bar until its event channel closes.
#[allow(clippy::needless_pass_by_value)] // the bar owns its surface and run for as long as it serves
pub fn serve(surface: Arc<dyn Surface>, events: Receiver<Event>, run: Run) {
    let (msgs, inbox) = channel::<Msg>();
    let forward = msgs.clone();
    std::thread::spawn(move || {
        for event in events {
            if forward.send(Msg::Event(event)).is_err() {
                return;
            }
        }
        let _ = forward.send(Msg::Closed);
    });
    let mut running: Option<(Sender<bool>, Arc<AtomicBool>)> = None;
    while let Ok(msg) = inbox.recv() {
        match msg {
            Msg::Closed => break,
            Msg::Event(Event::Submit(text)) => {
                let text = text.trim().to_owned();
                if text.is_empty() {
                    continue;
                }
                if running.is_some() {
                    surface.say("Still working on the last request. Press Escape to stop it.");
                    continue;
                }
                surface.say("Working…");
                let (answer_tx, answers) = channel();
                let stop = Arc::new(AtomicBool::new(false));
                running = Some((answer_tx, stop.clone()));
                let (surface, run, done) = (surface.clone(), run.clone(), msgs.clone());
                std::thread::spawn(move || {
                    let mut ask = BarAsk {
                        surface,
                        answers,
                        stop,
                    };
                    let _ = done.send(Msg::Done(run(&text, &mut ask)));
                });
            }
            Msg::Event(Event::Answer(answer)) => {
                if let Some((tx, _)) = &running {
                    let _ = tx.send(answer);
                }
            }
            Msg::Event(Event::Stop) => {
                if let Some((_, stop)) = &running {
                    stop.store(true, Ordering::SeqCst);
                }
            }
            Msg::Done(result) => {
                let stopped = running
                    .take()
                    .is_some_and(|(_, stop)| stop.load(Ordering::SeqCst));
                surface.say(&if stopped {
                    "Stopped".to_owned()
                } else {
                    result.unwrap_or_else(|why| why)
                });
            }
        }
    }
}

/// The shortcut the bar uses unless told otherwise.
pub const DEFAULT_SHORTCUT: &str = vivianne_tools::computer::DEFAULT_SHORTCUT;

/// Opens the command bar and serves it until the process ends: a request typed in the bar is a plain command, JSON
/// steps, or anything else for the chosen model to do by looking at the screen. Blocks; call it from a thread that may.
///
/// # Errors
/// The shortcut is taken, or there is no bar on this system.
pub fn run_forever(shortcut: &str, runtime: tokio::runtime::Handle) -> Result<(), String> {
    let (tx, rx) = channel();
    let surface = vivianne_tools::screen::bar(shortcut, tx)?;
    let run: Run = Arc::new(move |text, ask| {
        let mut eyes = crate::eyes::ProviderEyes::chosen(runtime.clone());
        vivianne_tools::screen::command(
            text,
            ask,
            eyes.as_mut()
                .map(|e| e as &mut dyn vivianne_tools::screen::Eyes),
        )
    });
    serve(surface, rx, run);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::mpsc;
    use std::time::Duration;

    #[derive(Default)]
    struct Window {
        log: Mutex<Vec<String>>,
    }

    impl Surface for Window {
        fn show(&self) {
            self.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push("show".into());
        }
        fn hide(&self) {
            self.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push("hide".into());
        }
        fn say(&self, text: &str) {
            self.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(format!("say {text}"));
        }
        fn ask(&self, what: &str, hand: bool) {
            self.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(format!("ask {what} {hand}"));
        }
    }

    impl Window {
        fn lines(&self) -> Vec<String> {
            self.log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
        }
        /// Waits until a line is there, so a test does not race the worker thread.
        fn wait_for(&self, line: &str) -> bool {
            for _ in 0..200 {
                if self.lines().iter().any(|l| l == line) {
                    return true;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            false
        }
    }

    fn start(
        run: Run,
    ) -> (
        Arc<Window>,
        mpsc::Sender<Event>,
        std::thread::JoinHandle<()>,
    ) {
        let window = Arc::new(Window::default());
        let (tx, rx) = mpsc::channel();
        let surface: Arc<dyn Surface> = window.clone();
        let handle = std::thread::spawn(move || serve(surface, rx, run));
        (window, tx, handle)
    }

    #[test]
    fn a_request_runs_and_its_result_is_shown() {
        let (window, tx, handle) = start(Arc::new(|text, _| Ok(format!("did {text}"))));
        tx.send(Event::Submit("open chrome".into())).ok();
        assert!(
            window.wait_for("say did open chrome"),
            "{:?}",
            window.lines()
        );
        assert!(window.lines().contains(&"say Working…".to_owned()));
        drop(tx);
        handle.join().ok();
    }

    #[test]
    fn a_failure_is_shown_as_it_is() {
        let (window, tx, handle) = start(Arc::new(|_, _| Err("no".into())));
        tx.send(Event::Submit("x".into())).ok();
        assert!(window.wait_for("say no"), "{:?}", window.lines());
        drop(tx);
        handle.join().ok();
    }

    #[test]
    fn a_question_goes_to_the_bar_and_the_answer_goes_back() {
        let run: Run = Arc::new(|_, ask| Ok(format!("allowed={}", ask.ask("Type \"hi\"", true))));
        let (window, tx, handle) = start(run);
        tx.send(Event::Submit("type hi".into())).ok();
        assert!(
            window.wait_for("ask Type \"hi\" true"),
            "{:?}",
            window.lines()
        );
        tx.send(Event::Answer(true)).ok();
        assert!(window.wait_for("say allowed=true"), "{:?}", window.lines());
        tx.send(Event::Submit("again".into())).ok();
        assert!(window.wait_for("ask Type \"hi\" true"));
        tx.send(Event::Answer(false)).ok();
        assert!(window.wait_for("say allowed=false"), "{:?}", window.lines());
        drop(tx);
        handle.join().ok();
    }

    #[test]
    fn stop_while_a_question_waits_is_a_no_and_says_stopped() {
        let run: Run = Arc::new(|_, ask| {
            if ask.ask("Click", true) {
                Ok("ran".into())
            } else {
                Err("not allowed".into())
            }
        });
        let (window, tx, handle) = start(run);
        tx.send(Event::Submit("click".into())).ok();
        assert!(window.wait_for("ask Click true"));
        tx.send(Event::Stop).ok();
        assert!(window.wait_for("say Stopped"), "{:?}", window.lines());
        drop(tx);
        handle.join().ok();
    }

    #[test]
    fn a_second_request_while_one_runs_is_turned_away() {
        let (release, wait) = mpsc::channel::<()>();
        let wait = Mutex::new(wait);
        let run: Run = Arc::new(move |_, _| {
            wait.lock().ok().and_then(|w| w.recv().ok());
            Ok("first done".into())
        });
        let (window, tx, handle) = start(run);
        tx.send(Event::Submit("one".into())).ok();
        assert!(window.wait_for("say Working…"));
        tx.send(Event::Submit("two".into())).ok();
        assert!(
            window.wait_for("say Still working on the last request. Press Escape to stop it."),
            "{:?}",
            window.lines()
        );
        release.send(()).ok();
        assert!(window.wait_for("say first done"));
        drop(tx);
        handle.join().ok();
    }

    #[test]
    fn an_empty_request_does_nothing() {
        let (window, tx, handle) = start(Arc::new(|_, _| Ok("ran".into())));
        tx.send(Event::Submit("   ".into())).ok();
        std::thread::sleep(Duration::from_millis(80));
        assert!(window.lines().is_empty(), "{:?}", window.lines());
        drop(tx);
        handle.join().ok();
    }
}
