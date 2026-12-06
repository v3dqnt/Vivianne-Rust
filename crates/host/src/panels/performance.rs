//! Performance (Settings, Diagnostics): what a list of frame times adds up to, and the in-memory log.

use serde::Serialize;

/// A frame has this long at 120 Hz, at 144 Hz and at 60 Hz.
pub const BUDGET_120: f32 = 1000.0 / 120.0;
pub const BUDGET_144: f32 = 1000.0 / 144.0;
pub const BUDGET_60: f32 = 1000.0 / 60.0;
/// Lines of the log shown.
const LOG_LINES: usize = 80;

/// What the frames so far add up to.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub fps: f32,
    pub average_ms: f32,
    pub p99_ms: f32,
    pub worst_ms: f32,
    /// The share of frames, 0 to 1, that fit each budget.
    #[serde(rename = "within120")]
    pub within_120: f32,
    #[serde(rename = "within144")]
    pub within_144: f32,
    #[serde(rename = "within60")]
    pub within_60: f32,
}

/// The numbers for a list of frame intervals in milliseconds. `None` with fewer than two frames.
#[must_use]
pub fn summarise(intervals: &[f32]) -> Option<Summary> {
    if intervals.len() < 2 {
        return None;
    }
    let count = intervals.len() as f32;
    let total: f32 = intervals.iter().sum();
    let average_ms = total / count;
    let mut sorted = intervals.to_vec();
    sorted.sort_by(f32::total_cmp);
    let p99_index = ((sorted.len() as f32 * 0.99).ceil() as usize).clamp(1, sorted.len()) - 1;
    let within =
        |budget: f32| intervals.iter().filter(|ms| **ms <= budget + 0.25).count() as f32 / count;
    Some(Summary {
        fps: if average_ms > 0.0 {
            1000.0 / average_ms
        } else {
            0.0
        },
        average_ms,
        p99_ms: sorted[p99_index],
        worst_ms: sorted[sorted.len() - 1],
        within_120: within(BUDGET_120),
        within_144: within(BUDGET_144),
        within_60: within(BUDGET_60),
    })
}

/// How one frame did: within the 120 Hz budget, within the 60 Hz one, or beyond.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Grade {
    Smooth,
    Fair,
    Slow,
}

#[must_use]
pub fn grade(ms: f32) -> Grade {
    if ms <= BUDGET_120 + 0.25 {
        Grade::Smooth
    } else if ms <= BUDGET_60 + 0.5 {
        Grade::Fair
    } else {
        Grade::Slow
    }
}

/// One line of the log as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogLine {
    pub time: String,
    pub category: &'static str,
    pub text: String,
}

fn time_of(at: u64) -> String {
    chrono::DateTime::from_timestamp(i64::try_from(at).unwrap_or(0), 0)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format("%H:%M:%S")
                .to_string()
        })
        .unwrap_or_default()
}

/// What the app has noted since it started, newest first.
#[must_use]
pub fn log() -> Vec<LogLine> {
    vivianne_core::debuglog::entries()
        .into_iter()
        .take(LOG_LINES)
        .map(|entry| LogLine {
            time: time_of(entry.at),
            category: entry.category,
            text: entry.text,
        })
        .collect()
}

pub fn clear_log() {
    vivianne_core::debuglog::clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_120_hz_run_reads_as_120_fps_and_all_frames_on_time() {
        let frames = vec![8.33_f32; 100];
        let s = summarise(&frames).expect("enough frames");
        assert!((s.fps - 120.0).abs() < 1.0);
        assert_eq!((s.within_120, s.within_60), (1.0, 1.0));
        assert!(s.within_144 < 0.01, "8.3 ms is too slow for 144 Hz");
    }

    #[test]
    fn one_slow_frame_shows_in_the_worst_and_the_tail_not_the_average() {
        let mut frames = vec![8.33_f32; 99];
        frames.push(50.0);
        let s = summarise(&frames).expect("enough frames");
        assert_eq!(s.worst_ms, 50.0);
        assert!(s.average_ms < 9.0 && s.p99_ms <= 50.0);
        assert!((s.within_120 - 0.99).abs() < 0.001);
        assert!(summarise(&[8.0]).is_none());
    }

    #[test]
    fn a_frame_is_smooth_within_the_120_hz_budget_fair_to_60_and_slow_beyond() {
        assert_eq!(grade(8.0), Grade::Smooth);
        assert_eq!(grade(15.0), Grade::Fair);
        assert_eq!(grade(40.0), Grade::Slow);
    }
}
