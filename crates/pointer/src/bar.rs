//! The command bar's two sides, so the bar's window and what runs behind it can be built and tested apart.

/// What the person did in the bar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Pressed Enter on a request.
    Submit(String),
    /// Answered a question the bar asked (Allow or Deny).
    Answer(bool),
    /// Pressed Escape, or Stop, while something was running.
    Stop,
}

/// The bar's window, as the program behind it drives it. Every call may come from any thread.
pub trait Surface: Send + Sync {
    /// Brings the bar to the front with the cursor in its box.
    fn show(&self);
    /// Puts away the bar.
    fn hide(&self);
    /// A line of status under the box.
    fn say(&self, text: &str);
    /// Asks Allow or Deny about one step. `hand` is true when it could cost something or the control is unnamed.
    fn ask(&self, what: &str, hand: bool);
}
