//! What the task screen does with scheduled tasks: which are enabled, paused or ended, searching them, clearing the
//! ended ones, running one now, and the form a task is written in. Port of the logic of `ui-schedule`.

use std::collections::BTreeSet;
use std::str::FromStr as _;
use std::sync::{Mutex, PoisonError};

use chrono::{DateTime, NaiveDate, NaiveTime};
use chrono_tz::Tz;

use super::domain::{self, CreateSpec, ScheduleError, Target, Task, Timing, is_recurring};
use super::store::{Due, Entry, Patch, Store, StoreError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Enabled,
    Paused,
    /// A one-time task that has been delivered, or whose time has gone: it cannot fire again.
    Ended,
}

impl State {
    pub const ALL: [Self; 3] = [Self::Enabled, Self::Paused, Self::Ended];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Enabled => "Enabled",
            Self::Paused => "Paused",
            Self::Ended => "Ended",
        }
    }
}

/// The one place a task's state is worked out (the filter and "clear ended" both ask here).
#[must_use]
pub fn state(entry: &Entry, now: i64) -> State {
    let task = &entry.task;
    if task.active {
        State::Enabled
    } else if !is_recurring(&task.timing) && task.scheduled_at <= now {
        // Its time has gone, delivered or not. One run early with "run now" and then paused still has it ahead.
        State::Ended
    } else {
        State::Paused
    }
}

/// Whether the task is listed: in the wanted state (`None`: any) and holding the query in its title, prompt or
/// linked conversation.
#[must_use]
pub fn shown(entry: &Entry, wanted: Option<State>, query: &str, now: i64) -> bool {
    let query = query.trim().to_lowercase();
    let linked = linked(&entry.task.target).unwrap_or_default();
    wanted.is_none_or(|w| state(entry, now) == w)
        && [entry.task.title.as_str(), &entry.task.prompt, linked]
            .iter()
            .any(|text| text.to_lowercase().contains(&query))
}

/// The conversation a task delivers to, when there is one already.
#[must_use]
pub fn linked(target: &Target) -> Option<&str> {
    match target {
        Target::Session { session_id } | Target::NewOnce { session_id, .. }
            if !session_id.is_empty() =>
        {
            Some(session_id)
        }
        _ => None,
    }
}

/// Removes the ended tasks, leaving enabled and paused ones. How many went.
///
/// # Errors
/// The store cannot be read or written.
pub fn clear_ended(store: &Store, now: i64) -> Result<usize, StoreError> {
    let mut ended = Vec::new();
    let mut offset = 0;
    loop {
        let (page, total) = store.list(Some(false), offset, super::store::MAX_PAGE)?;
        offset += page.len();
        ended.extend(page.into_iter().filter(|e| state(e, now) == State::Ended));
        if offset >= total {
            break;
        }
    }
    let mut cleared = 0;
    for entry in ended {
        // One changed since it was read is left alone.
        match store.delete(&entry.task.id, Some(entry.task.updated_at)) {
            Ok(()) => cleared += 1,
            Err(StoreError::Conflict | StoreError::NotFound(_)) => {}
            Err(other) => return Err(other),
        }
    }
    Ok(cleared)
}

/// A delivery asked for now. The schedule does not move: what is due next stays due then.
#[must_use]
pub fn run_now(entry: Entry, now: i64) -> Due {
    let next = Some(entry.task.scheduled_at);
    Due {
        entry,
        occurrence_at: now,
        next_scheduled_at: next,
    }
}

/// Tasks the person asked to run, waiting for their conversation to be free.
static QUEUE: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

fn queue() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    QUEUE.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn ask_to_run(id: &str) {
    queue().insert(id.to_owned());
}

#[must_use]
pub fn is_queued(id: &str) -> bool {
    queue().contains(id)
}

#[must_use]
pub fn queued() -> Vec<String> {
    queue().iter().cloned().collect()
}

pub fn dequeue(id: &str) {
    queue().remove(id);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    Once,
    Minutes,
    Hours,
    Daily,
    Weekly,
    Monthly,
    /// A five-field cron expression.
    Custom,
}

impl Repeat {
    pub const ALL: [Self; 7] = [
        Self::Once,
        Self::Minutes,
        Self::Hours,
        Self::Daily,
        Self::Weekly,
        Self::Monthly,
        Self::Custom,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Once => "Once",
            Self::Minutes => "Every few minutes",
            Self::Hours => "Every few hours",
            Self::Daily => "Daily",
            Self::Weekly => "Weekly",
            Self::Monthly => "Monthly",
            Self::Custom => "Custom (cron)",
        }
    }
}

/// Where a new or edited task delivers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destination {
    /// The conversation it is already tied to.
    Current,
    /// A new conversation, made at the first delivery and then reused.
    OneNew,
    NewEachTime,
}

/// A task as the form holds it. Only the fields its `repeat` uses are read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub title: String,
    pub prompt: String,
    pub repeat: Repeat,
    /// `YYYY-MM-DD`, for once.
    pub date: String,
    /// `HH:MM`, for once, daily, weekly and monthly.
    pub time: String,
    /// For every few minutes or hours.
    pub every: String,
    /// Monday is 1.
    pub weekdays: BTreeSet<u8>,
    pub month_day: String,
    pub cron: String,
    pub zone: String,
    pub destination: Destination,
}

/// This machine's time zone by its IANA name, else UTC.
#[must_use]
pub fn local_zone() -> String {
    iana_time_zone::get_timezone()
        .ok()
        .filter(|name| Tz::from_str(name).is_ok())
        .unwrap_or_else(|| "UTC".to_owned())
}

fn wall(ms: i64, zone: &str) -> Option<(String, String)> {
    let tz = Tz::from_str(zone).ok()?;
    let at = DateTime::from_timestamp_millis(ms)?.with_timezone(&tz);
    Some((
        at.format("%Y-%m-%d").to_string(),
        at.format("%H:%M").to_string(),
    ))
}

/// `HH:MM` from the stored `HH:MM:SS`.
fn short(time: &str) -> String {
    time.get(..5).unwrap_or(time).to_owned()
}

impl Draft {
    /// An empty form: once, an hour from `now`, in a new conversation that is then reused.
    #[must_use]
    pub fn new(now: i64, zone: &str) -> Self {
        let (date, time) = wall(now + 3_600_000, zone).unwrap_or_default();
        Self {
            title: String::new(),
            prompt: String::new(),
            repeat: Repeat::Once,
            date,
            time,
            every: "30".to_owned(),
            weekdays: BTreeSet::from([1]),
            month_day: "1".to_owned(),
            cron: "0 9 * * 1-5".to_owned(),
            zone: zone.to_owned(),
            destination: Destination::OneNew,
        }
    }

    /// The form filled from a stored task.
    #[must_use]
    pub fn of(task: &Task, zone: &str) -> Self {
        let mut draft = Self::new(task.scheduled_at, zone);
        draft.title.clone_from(&task.title);
        draft.prompt.clone_from(&task.prompt);
        // The moment it is due, as this zone's clock reads it.
        if let Some((date, time)) = wall(task.scheduled_at, zone) {
            (draft.date, draft.time) = (date, time);
        }
        draft.destination = match &task.target {
            Target::New { .. } => Destination::NewEachTime,
            target if linked(target).is_some() => Destination::Current,
            _ => Destination::OneNew,
        };
        match &task.timing {
            Timing::After { .. } | Timing::At { .. } => {}
            Timing::AtLocal {
                date,
                time,
                time_zone,
            } => {
                draft.date.clone_from(date);
                draft.time = short(time);
                draft.zone.clone_from(time_zone);
            }
            Timing::Every { every_seconds } if every_seconds % 3600 == 0 => {
                draft.repeat = Repeat::Hours;
                draft.every = (every_seconds / 3600).to_string();
            }
            Timing::Every { every_seconds } => {
                // ponytail: an interval with odd seconds reads rounded down; it is only rewritten if timing is edited.
                draft.repeat = Repeat::Minutes;
                draft.every = (every_seconds / 60).to_string();
            }
            Timing::Daily { time, time_zone } => {
                draft.repeat = Repeat::Daily;
                draft.time = short(time);
                draft.zone.clone_from(time_zone);
            }
            Timing::Weekly {
                time,
                time_zone,
                weekdays,
            } => {
                draft.repeat = Repeat::Weekly;
                draft.time = short(time);
                draft.zone.clone_from(time_zone);
                draft.weekdays = weekdays.iter().copied().collect();
            }
            Timing::Cron {
                expression,
                time_zone,
            } => {
                draft.zone.clone_from(time_zone);
                draft.cron.clone_from(expression);
                draft.repeat = Repeat::Custom;
                if let Some((time, day)) = monthly(expression) {
                    draft.repeat = Repeat::Monthly;
                    draft.time = time;
                    draft.month_day = day;
                }
            }
        }
        draft
    }

    /// What the form says about when, checked by the schedule's own rules.
    ///
    /// # Errors
    /// A field does not read, or the rules refuse it.
    pub fn timing(&self) -> Result<Timing, String> {
        let time = NaiveTime::parse_from_str(self.time.trim(), "%H:%M")
            .map_err(|_| "The time must be HH:MM, like 09:30.".to_owned());
        let seconds = |time: NaiveTime| time.format("%H:%M:%S").to_string();
        let every = |unit: u64| {
            self.every
                .trim()
                .parse::<u64>()
                .ok()
                .filter(|n| *n > 0)
                .and_then(|n| n.checked_mul(unit))
                .ok_or_else(|| "The interval must be a whole number above zero.".to_owned())
        };
        let zone = self.zone.trim().to_owned();
        let timing = match self.repeat {
            Repeat::Once => {
                NaiveDate::parse_from_str(self.date.trim(), "%Y-%m-%d")
                    .map_err(|_| "The date must be YYYY-MM-DD.".to_owned())?;
                Timing::AtLocal {
                    date: self.date.trim().to_owned(),
                    time: seconds(time?),
                    time_zone: zone,
                }
            }
            Repeat::Minutes => Timing::Every {
                every_seconds: every(60)?,
            },
            Repeat::Hours => Timing::Every {
                every_seconds: every(3600)?,
            },
            Repeat::Daily => Timing::Daily {
                time: seconds(time?),
                time_zone: zone,
            },
            Repeat::Weekly => Timing::Weekly {
                time: seconds(time?),
                time_zone: zone,
                weekdays: self.weekdays.iter().copied().collect(),
            },
            Repeat::Monthly => {
                let time = time?;
                let day: u32 = self
                    .month_day
                    .trim()
                    .parse()
                    .ok()
                    .filter(|d| (1..=31).contains(d))
                    .ok_or_else(|| "The day of the month must be 1 to 31.".to_owned())?;
                Timing::Cron {
                    expression: format!("{} {} {day} * *", time.format("%-M"), time.format("%-H")),
                    time_zone: zone,
                }
            }
            Repeat::Custom => Timing::Cron {
                expression: self.cron.trim().to_owned(),
                time_zone: zone,
            },
        };
        domain::normalize(&timing).map_err(|e| e.to_string())
    }

    fn when_fields(&self) -> impl PartialEq + '_ {
        (
            self.repeat,
            &self.date,
            &self.time,
            &self.every,
            &self.weekdays,
            &self.month_day,
            &self.cron,
            &self.zone,
        )
    }

    fn target(&self, before: Option<&Target>) -> Target {
        let create = CreateSpec::default();
        match (self.destination, before) {
            (Destination::Current, Some(before)) => before.clone(),
            (Destination::NewEachTime, _) => Target::New { create },
            _ => Target::NewOnce {
                session_id: String::new(),
                create,
            },
        }
    }

    /// The fields changed since `base`, put over `latest`: the timing fields travel together.
    #[must_use]
    pub fn over(self, base: &Self, latest: Self) -> Self {
        let moved = self.when_fields() != base.when_fields();
        let mut out = latest;
        if self.title != base.title {
            out.title = self.title;
        }
        if self.prompt != base.prompt {
            out.prompt = self.prompt;
        }
        if self.destination != base.destination {
            out.destination = self.destination;
        }
        if moved {
            (out.repeat, out.date, out.time, out.every) =
                (self.repeat, self.date, self.time, self.every);
            (out.weekdays, out.month_day, out.cron, out.zone) =
                (self.weekdays, self.month_day, self.cron, self.zone);
        }
        out
    }

    /// A new task from the form.
    ///
    /// # Errors
    /// The title, prompt or timing is refused, or it would never fire.
    pub fn create(&self, id: &str, now: i64) -> Result<Task, String> {
        domain::create(
            id,
            &self.title,
            &self.prompt,
            &self.timing()?,
            self.target(None),
            now,
        )
        .map_err(|e: ScheduleError| e.to_string())
    }

    /// Only what differs from `task`: an unchanged timing is left out, so saving a new title does not move the next
    /// run. `None` when nothing changed.
    ///
    /// # Errors
    /// A changed field is refused.
    pub fn patch(&self, task: &Task, zone: &str) -> Result<Option<Patch>, String> {
        let before = Self::of(task, zone);
        let mut patch = Patch::default();
        if self.title != before.title {
            patch.title = Some(domain::check_title(&self.title).map_err(|e| e.to_string())?);
        }
        if self.prompt != before.prompt {
            patch.prompt = Some(domain::check_prompt(&self.prompt).map_err(|e| e.to_string())?);
        }
        if self.when_fields() != before.when_fields() {
            patch.timing = Some(self.timing()?);
        }
        if self.destination != before.destination {
            patch.target = Some(self.target(Some(&task.target)));
        }
        let changed = patch.title.is_some()
            || patch.prompt.is_some()
            || patch.timing.is_some()
            || patch.target.is_some();
        Ok(changed.then_some(patch))
    }
}

/// `(HH:MM, day)` when a cron expression is "that day of every month".
fn monthly(expression: &str) -> Option<(String, String)> {
    let fields: Vec<&str> = expression.split_whitespace().collect();
    let [minute, hour, day, "*", "*"] = fields[..] else {
        return None;
    };
    let (minute, hour, day) = (
        minute.parse::<u32>().ok()?,
        hour.parse::<u32>().ok()?,
        day.parse::<u32>().ok()?,
    );
    (minute < 60 && hour < 24 && (1..=31).contains(&day))
        .then(|| (format!("{hour:02}:{minute:02}"), day.to_string()))
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
