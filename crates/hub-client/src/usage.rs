//! Reporting what this device used, and reading what all of a person's devices reported.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Client, Error, Request, Transport, segment};

/// The most rows the service takes in one report.
const MOST_SENT: usize = 200;

/// One model's use on one day. The service keeps the same shape.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub day: String,
    pub model: String,
    pub requests: u64,
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    /// Millionths of a US dollar.
    pub cost_micros: u64,
    pub cost_partial: bool,
}

#[derive(Deserialize)]
struct Rows {
    rows: Vec<Row>,
}

impl<T: Transport> Client<T> {
    /// Replaces what `device` said before about these days and models.
    ///
    /// # Errors
    /// The service refused or did not answer.
    pub async fn report_usage(&self, device: &str, rows: &[Row]) -> Result<(), Error> {
        let path = format!("/v1/usage/{}", segment(device));
        for some in rows.chunks(MOST_SENT) {
            let request = Request::put(path.clone(), json!({ "rows": some }));
            self.call::<Value>(request, true).await?;
        }
        Ok(())
    }

    /// Every device's use added together, newest day first.
    ///
    /// # Errors
    /// The service refused or did not answer.
    pub async fn usage(&self) -> Result<Vec<Row>, Error> {
        let all: Rows = self
            .call(Request::get("/v1/usage".to_owned()), true)
            .await?;
        Ok(all.rows)
    }
}
