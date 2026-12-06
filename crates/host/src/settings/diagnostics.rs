//! Settings, Diagnostics: sharing usage data, what was recorded here, crash reports, and sending a report. Only counts,
//! names and crash traces; never what was written in a thread.

use serde::Serialize;
use serde_json::json;
use vivianne_telemetry::{CrashRecord, Report, Summary};

use crate::dates::civil;

/// Longest stack trace shown, in lines.
const TRACE_LINES: usize = 60;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Sharing {
    /// Off unless the person turned it on.
    pub share: bool,
    /// Where a report is uploaded when sharing is on.
    pub endpoint: String,
}

fn sharing_of(settings: &serde_json::Value) -> Sharing {
    Sharing {
        share: settings
            .get("telemetryEnabled")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        endpoint: settings
            .get("telemetryEndpoint")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned(),
    }
}

pub async fn sharing() -> Sharing {
    sharing_of(&vivianne_ai::host::read_settings_json().await)
}

async fn save(key: &'static str, value: serde_json::Value) -> Result<(), String> {
    vivianne_ai::host::update_settings(move |s| s[key] = value)
        .await
        .map(drop)
}

/// # Errors
/// The settings file cannot be written.
pub async fn set_sharing(on: bool) -> Result<(), String> {
    save("telemetryEnabled", json!(on)).await
}

/// # Errors
/// The settings file cannot be written.
pub async fn set_endpoint(address: &str) -> Result<(), String> {
    save("telemetryEndpoint", json!(address.trim())).await
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Crash {
    pub time: String,
    pub message: String,
    pub trace: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Kind {
    pub name: String,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Recorded {
    pub events: u32,
    /// When the first was recorded; empty when there is none.
    pub since: String,
    pub kinds: Vec<Kind>,
    pub crashes: Vec<Crash>,
}

/// `YYYY-MM-DD HH:MM` (UTC) for a time in Unix milliseconds.
#[must_use]
pub fn time_text(ms: u64) -> String {
    let secs = ms / 1000;
    let (y, m, d) = civil(i64::try_from(secs / 86_400).unwrap_or(0));
    let minute_of_day = (secs % 86_400) / 60;
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02} UTC",
        minute_of_day / 60,
        minute_of_day % 60
    )
}

fn crash_row(crash: &CrashRecord) -> Crash {
    let mut trace = vec![
        format!("at {}", crash.location),
        format!("version {} on {}", crash.app_version, crash.os),
    ];
    trace.extend(crash.backtrace.lines().take(TRACE_LINES).map(str::to_owned));
    Crash {
        time: time_text(crash.ts),
        message: crash.message.clone(),
        trace,
    }
}

fn recorded_of(summary: &Summary) -> Recorded {
    Recorded {
        events: u32::try_from(summary.event_count).unwrap_or(u32::MAX),
        since: summary.first_event_ts.map(time_text).unwrap_or_default(),
        kinds: summary
            .kinds
            .iter()
            .map(|(kind, count)| Kind {
                name: kind.clone(),
                count: u32::try_from(*count).unwrap_or(u32::MAX),
            })
            .collect(),
        crashes: summary.crashes.iter().map(crash_row).collect(),
    }
}

/// What is recorded on this computer.
pub async fn recorded() -> Recorded {
    recorded_of(
        &tokio::task::spawn_blocking(vivianne_telemetry::summary)
            .await
            .unwrap_or_default(),
    )
}

/// Deletes every recorded event and crash on this computer.
///
/// # Errors
/// The records cannot be removed.
pub async fn clear() -> Result<(), String> {
    tokio::task::spawn_blocking(vivianne_telemetry::clear)
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

/// What Send says: where the report was saved, and whether it was uploaded.
fn report_outcome(result: &Result<Report, String>) -> String {
    match result {
        Err(why) => why.clone(),
        Ok(report) => {
            let saved = format!("Saved to {}.", report.path.display());
            match (&report.upload_error, report.uploaded) {
                (_, true) => format!("{saved} Uploaded."),
                (Some(why), false) => format!("{saved} Not uploaded: {why}."),
                (None, false) => {
                    format!("{saved} Not uploaded: sharing is off or no https:// address is set.")
                }
            }
        }
    }
}

/// Saves a report, and uploads it if sharing is on. What to say about it.
///
/// # Errors
/// Nothing written, or the report could not be saved.
pub async fn send(text: &str, attach: bool) -> Result<String, String> {
    if text.trim().is_empty() {
        return Err("Write a few words first.".to_owned());
    }
    let result = vivianne_telemetry::submit_report(text, attach).await;
    result.as_ref().map_err(Clone::clone)?;
    Ok(report_outcome(&result))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn report(uploaded: bool, error: Option<&str>) -> Result<Report, String> {
        Ok(Report {
            path: PathBuf::from("r.json"),
            uploaded,
            upload_error: error.map(str::to_owned),
        })
    }

    #[test]
    fn send_says_where_the_report_went_and_whether_it_was_uploaded() {
        assert!(report_outcome(&report(true, None)).ends_with("Uploaded."));
        assert!(
            report_outcome(&report(false, Some("no route"))).contains("Not uploaded: no route")
        );
        assert!(report_outcome(&report(false, None)).contains("sharing is off"));
        assert!(report_outcome(&report(false, None)).starts_with("Saved to r.json"));
        assert_eq!(report_outcome(&Err("boom".to_owned())), "boom");
    }

    #[test]
    fn a_time_is_shown_as_a_utc_date_and_minute() {
        assert_eq!(time_text(0), "1970-01-01 00:00 UTC");
        assert_eq!(time_text(1_763_600_000_000), "2025-11-20 00:53 UTC");
    }
}
