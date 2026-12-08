//! Keeps memory writes to a few a turn, counted by the loop rather than trusted to the model. A model that saves
//! everything it sees fills memory with noise; the answer says what to do instead.

use vivianne_core::ToolCall;

/// Most `remember` calls in one run, which is one turn of the person's.
pub const MAX_WRITES: usize = 5;

#[derive(Debug, Default)]
pub struct Writes(usize);

impl Writes {
    /// `Some(why)` when `call` is a memory write past the limit, to be answered with instead of running it.
    pub fn refuse(&mut self, call: &ToolCall) -> Option<String> {
        if call.name != "remember" {
            return None;
        }
        self.0 += 1;
        (self.0 > MAX_WRITES).then(|| {
            format!(
                "error: {MAX_WRITES} memories were saved this turn, which is the most. Keep what matters most, and save the rest in a later turn if it still matters."
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn call(name: &str) -> ToolCall {
        ToolCall {
            id: "c".into(),
            name: name.into(),
            args: json!({}),
        }
    }

    #[test]
    fn only_memory_writes_count_and_the_sixth_is_refused() {
        let mut writes = Writes::default();
        for _ in 0..20 {
            assert!(writes.refuse(&call("recall")).is_none());
        }
        for _ in 0..MAX_WRITES {
            assert!(writes.refuse(&call("remember")).is_none());
        }
        assert!(
            writes
                .refuse(&call("remember"))
                .is_some_and(|w| w.contains("most"))
        );
        assert!(writes.refuse(&call("read")).is_none());
    }
}
