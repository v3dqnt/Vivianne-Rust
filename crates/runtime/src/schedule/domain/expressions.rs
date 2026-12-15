//! Part of `domain.rs`.

use super::{FromStr, NaiveTime, Schedule, ScheduleError, Tz};

pub(super) fn zone(name: &str) -> Result<Tz, ScheduleError> {
    Tz::from_str(name.trim()).map_err(|_| {
        ScheduleError::InvalidTimeZone(format!(
            "`{name}` is not a time zone name such as Europe/Paris or UTC."
        ))
    })
}

pub(super) fn clock(value: &str, what: &str) -> Result<NaiveTime, ScheduleError> {
    let bytes = value.as_bytes();
    let shaped = value.len() >= 8
        && bytes[2] == b':'
        && bytes[5] == b':'
        && (value.len() == 8 || (bytes[8] == b'.' && (10..=12).contains(&value.len())))
        && value
            .char_indices()
            .all(|(i, c)| matches!(i, 2 | 5 | 8) && matches!(c, ':' | '.') || c.is_ascii_digit());
    NaiveTime::parse_from_str(value, "%H:%M:%S%.f")
        .ok()
        .filter(|_| shaped)
        .ok_or_else(|| {
            ScheduleError::InvalidRule(format!(
                "{what} must be a local time HH:MM:SS (optionally with .mmm), like 09:30:00."
            ))
        })
}

pub(super) fn weekdays(list: &[u8]) -> Result<Vec<u8>, ScheduleError> {
    if list.is_empty() {
        return Err(ScheduleError::InvalidRule(
            "weekly.weekdays must be a non-empty array of ISO weekday numbers.".into(),
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for day in list {
        if !(1..=7).contains(day) {
            return Err(ScheduleError::InvalidRule(
                "Each weekly.weekdays entry must be an integer from 1 (Monday) through 7 (Sunday)."
                    .into(),
            ));
        }
        if !seen.insert(*day) {
            return Err(ScheduleError::InvalidRule(format!(
                "weekly.weekdays must not repeat weekday {day}."
            )));
        }
    }
    Ok(seen.into_iter().collect())
}

/// The day-of-week field of a standard cron expression (0 or 7 is Sunday, 1 Monday) as the `cron` crate reads it
/// (1 is Sunday, 2 Monday ... 7 Saturday): numbers, ranges and steps are written out one by one; names are left alone.
pub(super) fn crate_weekdays(field: &str) -> Result<String, ScheduleError> {
    let bad = || ScheduleError::InvalidRule(format!("`{field}` is not a day-of-week field."));
    let number = |text: &str| -> Result<u32, ScheduleError> {
        let n: u32 = text.parse().map_err(|_| bad())?;
        if n > 7 { Err(bad()) } else { Ok(n) }
    };
    let mapped = |n: u32| n % 7 + 1;
    let mut parts = Vec::new();
    for item in field.split(',') {
        let (range, step) = match item.split_once('/') {
            Some((range, step)) => (
                range,
                Some(
                    step.parse::<u32>()
                        .ok()
                        .filter(|s| *s > 0)
                        .ok_or_else(bad)?,
                ),
            ),
            None => (item, None),
        };
        if range == "*" || !range.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            // `*`, `*/2` and names mean the same in both.
            parts.push(item.to_owned());
            continue;
        }
        let (from, to) = match range.split_once('-') {
            Some((from, to)) => (number(from)?, number(to)?),
            None if step.is_some() => (number(range)?, 6),
            None => (number(range)?, number(range)?),
        };
        // `5-7` is Friday to Sunday; Sunday is both 0 and 7.
        let to = if to < from { return Err(bad()) } else { to };
        parts.extend(
            (from..=to)
                .step_by(step.unwrap_or(1) as usize)
                .map(|n| mapped(n).to_string()),
        );
    }
    Ok(parts.join(","))
}

/// A standard five-field cron expression as a schedule.
pub fn cron_schedule(expression: &str) -> Result<Schedule, ScheduleError> {
    let fields: Vec<&str> = expression.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(ScheduleError::InvalidRule(format!(
            "cron takes five fields (minute hour day-of-month month day-of-week), not {}.",
            fields.len()
        )));
    }
    let weekdays = crate_weekdays(fields[4])?;
    let written = format!(
        "0 {} {} {} {} {}",
        fields[0], fields[1], fields[2], fields[3], weekdays
    );
    Schedule::from_str(&written).map_err(|e| {
        ScheduleError::InvalidRule(format!("`{expression}` is not a cron expression: {e}"))
    })
}
