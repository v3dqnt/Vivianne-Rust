//! Voice: dictation into the composer, and live conversation. Events come back one JSON object per call.

use std::sync::Arc;

use napi::threadsafe_function::{ErrorStrategy, ThreadsafeFunction, ThreadsafeFunctionCallMode};
use napi::{Env, JsFunction, Result};
use napi_derive::napi;
use vivianne_host::voice;

use crate::chat::failed;

/// Starts `kind` (`dictation` or `live`). Each event reaches `onEvent` as JSON; a start that cannot happen (no key,
/// no microphone) throws with the reason.
#[napi(
    catch_unwind,
    ts_args_type = "kind: string, onEvent: (json: string) => void"
)]
pub fn start_voice(env: Env, kind: String, on_event: JsFunction) -> Result<()> {
    let mut listener: ThreadsafeFunction<String, ErrorStrategy::Fatal> =
        on_event.create_threadsafe_function(0, |ctx| Ok(vec![ctx.value]))?;
    listener.unref(&env)?;
    let send = Arc::new(move |json: String| {
        listener.call(json, ThreadsafeFunctionCallMode::NonBlocking);
    });
    match kind.as_str() {
        "dictation" => voice::start_dictation(send),
        "live" => voice::start_live(send),
        other => Err(format!("unknown voice kind: {other}")),
    }
    .map_err(failed)
}

/// Stops the running voice session. Dictation says its last words first.
#[napi(catch_unwind)]
pub fn stop_voice() {
    voice::stop();
}

/// What a tool answered, for a live `call` event.
#[napi(catch_unwind)]
pub fn answer_voice(call_id: String, text: String) {
    voice::answer(&call_id, &text);
}

/// Whether a voice session is running.
#[napi(catch_unwind)]
pub fn voice_running() -> bool {
    voice::running()
}

/// News of work started earlier, for the live voice to say.
#[napi(catch_unwind)]
pub fn report_voice(text: String) {
    voice::report(&text);
}
