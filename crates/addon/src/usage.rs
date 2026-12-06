//! The Usage page.

use napi::bindgen_prelude::AsyncTask;
use napi_derive::napi;
use vivianne_host::usage;

use crate::job::Job;
use crate::providers::read;

/// `ask` is a JSON object: `{range: "week" | "month" | "all", mode: "daily" | "weekly" | "cumulative"}`.
#[napi(ts_return_type = "Promise<string>")]
#[must_use]
pub fn usage_page(ask: String) -> AsyncTask<Job> {
    read(move || async move {
        let ask = serde_json::from_str(&ask)
            .map_err(|_| "That is not a view of this page.".to_owned())?;
        Ok(usage::view(ask).await)
    })
}

/// Changes whenever something new is recorded.
#[napi]
#[must_use]
pub fn usage_version() -> i64 {
    i64::try_from(usage::version()).unwrap_or(i64::MAX)
}
