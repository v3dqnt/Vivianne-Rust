//! The Trace page, one object per conversation.

use std::sync::Arc;

use napi::Result;
use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::panels::trace::{Ask, Trace};

use crate::chat::{failed, json};
use crate::job::Job;
use crate::providers::read;

#[napi]
#[derive(Debug)]
pub struct NativeTrace {
    trace: Arc<Trace>,
}

#[allow(clippy::needless_pass_by_value, dead_code)]
#[napi(catch_unwind)]
pub fn open_trace(thread: String) -> Result<NativeTrace> {
    Ok(NativeTrace {
        trace: Arc::new(Trace::open(&thread).map_err(failed)?),
    })
}

#[napi]
impl NativeTrace {
    /// The promise gives whether anything changed.
    #[napi(ts_return_type = "Promise<string>")]
    pub fn refresh(&self, running: bool) -> AsyncTask<Job> {
        let trace = self.trace.clone();
        read(move || async move { Ok(trace.refresh(running).await) })
    }

    #[allow(clippy::needless_pass_by_value)]
    /// `ask` is a JSON object: `{folded, calls, search, selected}`.
    #[napi(catch_unwind)]
    pub fn view(&self, ask: String) -> Result<String> {
        let ask: Ask = serde_json::from_str(&ask)
            .map_err(|_| failed("That is not a view of this page.".to_owned()))?;
        json(&self.trace.view(&ask))
    }

    #[napi(catch_unwind)]
    pub fn detail(&self, index: u32) -> Result<String> {
        json(&self.trace.detail(index as usize))
    }
}
