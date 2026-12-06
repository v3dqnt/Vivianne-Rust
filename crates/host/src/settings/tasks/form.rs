//! The task form. The interface holds it: what is typed, what it was filled with, and which copy of the task that was,
//! so a task changed elsewhere is never silently written over.

use serde::{Deserialize, Serialize};
use vivianne_runtime::schedule::board::{self, Destination, Draft, Repeat};
use vivianne_runtime::schedule::store::{Entry, Store, StoreError};

const GONE: &str = "That task is no longer there.";
const STALE: &str = "This task changed since you opened it.";

/// How often, as (repeat, id).
const REPEATS: [(Repeat, &str); 7] = [
    (Repeat::Once, "once"),
    (Repeat::Minutes, "minutes"),
    (Repeat::Hours, "hours"),
    (Repeat::Daily, "daily"),
    (Repeat::Weekly, "weekly"),
    (Repeat::Monthly, "monthly"),
    (Repeat::Custom, "custom"),
];

const DESTINATIONS: [(Destination, &str, &str); 3] = [
    (Destination::Current, "current", "Current conversation"),
    (Destination::OneNew, "oneNew", "One new conversation"),
    (
        Destination::NewEachTime,
        "newEachTime",
        "A new one every time",
    ),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Fields {
    pub title: String,
    pub prompt: String,
    pub repeat: String,
    pub date: String,
    pub time: String,
    pub every: String,
    /// Monday is 1.
    pub weekdays: Vec<u8>,
    pub month_day: String,
    pub cron: String,
    pub zone: String,
    pub destination: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    /// None for a new task.
    pub id: Option<String>,
    /// The task's `updatedAt` when the form was filled.
    pub seen: i64,
    pub fields: Fields,
    /// The fields as filled.
    pub filled: Fields,
    /// The time zone it was filled in.
    pub filled_in: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choice {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Choices {
    pub repeats: Vec<Choice>,
    /// `current` only makes sense for a task already tied to a conversation.
    pub destinations: Vec<Choice>,
}

#[must_use]
pub fn choices() -> Choices {
    let choice = |id: &str, label: &str| Choice {
        id: id.to_owned(),
        label: label.to_owned(),
    };
    Choices {
        repeats: REPEATS
            .iter()
            .map(|(r, id)| choice(id, r.label()))
            .collect(),
        destinations: DESTINATIONS
            .iter()
            .map(|(_, id, label)| choice(id, label))
            .collect(),
    }
}

fn fields_of(draft: &Draft) -> Fields {
    Fields {
        title: draft.title.clone(),
        prompt: draft.prompt.clone(),
        repeat: REPEATS
            .iter()
            .find(|(r, _)| *r == draft.repeat)
            .map_or("once", |(_, id)| id)
            .to_owned(),
        date: draft.date.clone(),
        time: draft.time.clone(),
        every: draft.every.clone(),
        weekdays: draft.weekdays.iter().copied().collect(),
        month_day: draft.month_day.clone(),
        cron: draft.cron.clone(),
        zone: draft.zone.clone(),
        destination: DESTINATIONS
            .iter()
            .find(|(d, _, _)| *d == draft.destination)
            .map_or("oneNew", |(_, id, _)| id)
            .to_owned(),
    }
}

fn draft_of(fields: &Fields) -> Result<Draft, String> {
    let repeat = REPEATS
        .iter()
        .find(|(_, id)| *id == fields.repeat)
        .map(|(r, _)| *r)
        .ok_or_else(|| format!("There is no repeat called {}.", fields.repeat))?;
    let destination = DESTINATIONS
        .iter()
        .find(|(_, id, _)| *id == fields.destination)
        .map(|(d, _, _)| *d)
        .ok_or_else(|| format!("There is no destination called {}.", fields.destination))?;
    Ok(Draft {
        title: fields.title.clone(),
        prompt: fields.prompt.clone(),
        repeat,
        date: fields.date.clone(),
        time: fields.time.clone(),
        every: fields.every.clone(),
        weekdays: fields.weekdays.iter().copied().collect(),
        month_day: fields.month_day.clone(),
        cron: fields.cron.clone(),
        zone: fields.zone.clone(),
        destination,
    })
}

fn filled(entry: Option<&Entry>, draft: &Draft, zone: &str) -> Form {
    let fields = fields_of(draft);
    Form {
        id: entry.map(|e| e.task.id.clone()),
        seen: entry.map_or(0, |e| e.task.updated_at),
        filled: fields.clone(),
        fields,
        filled_in: zone.to_owned(),
    }
}

fn find(store: &Store, id: &str) -> Result<Entry, String> {
    super::all(store)
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|e| e.task.id == id)
        .ok_or_else(|| GONE.to_owned())
}

/// The form for a new task (`None`) or an existing one.
///
/// # Errors
/// The task is gone, or the store cannot be read.
pub fn open_in(store: &Store, id: Option<&str>, at: i64) -> Result<Form, String> {
    let zone = board::local_zone();
    match id {
        None => Ok(filled(None, &Draft::new(at, &zone), &zone)),
        Some(id) => {
            let entry = find(store, id)?;
            Ok(filled(Some(&entry), &Draft::of(&entry.task, &zone), &zone))
        }
    }
}

/// Whether there is something to save.
///
/// # Errors
/// Why what is typed cannot be saved, or that the task changed or went.
pub fn savable_in(store: &Store, form: &Form, at: i64) -> Result<bool, String> {
    let draft = draft_of(&form.fields)?;
    match &form.id {
        None => draft.create("new", at).map(|_| true),
        Some(id) => {
            let entry = find(store, id)?;
            if entry.task.updated_at != form.seen {
                return Err(STALE.to_owned());
            }
            Ok(draft.patch(&entry.task, &form.filled_in)?.is_some())
        }
    }
}

/// Saves the form and gives it back filled from what was stored.
///
/// # Errors
/// Fields the rules refuse, a task changed or gone since the form was filled, or a failed write.
pub fn save_in(store: &Store, form: &Form, at: i64) -> Result<Form, String> {
    let draft = draft_of(&form.fields)?;
    let said = |e: StoreError| match e {
        StoreError::Conflict => STALE.to_owned(),
        other => other.to_string(),
    };
    let entry = match &form.id {
        None => store
            .add(draft.create(&uuid::Uuid::new_v4().to_string(), at)?)
            .map_err(said)?,
        Some(id) => {
            let entry = find(store, id)?;
            if entry.task.updated_at != form.seen {
                return Err(STALE.to_owned());
            }
            match draft.patch(&entry.task, &form.filled_in)? {
                None => entry,
                Some(patch) => store.edit(id, &patch, Some(form.seen), at).map_err(said)?,
            }
        }
    };
    Ok(filled(
        Some(&entry),
        &Draft::of(&entry.task, &form.filled_in),
        &form.filled_in,
    ))
}

/// After a task changed elsewhere: the fields the person changed, put over the latest copy, to be looked at and saved.
///
/// # Errors
/// The task is gone, or fields that name nothing.
pub fn review_in(store: &Store, form: &Form) -> Result<Form, String> {
    let entry = find(store, form.id.as_deref().ok_or(GONE)?)?;
    let latest = Draft::of(&entry.task, &form.filled_in);
    let merged = draft_of(&form.fields)?.over(&draft_of(&form.filled)?, latest.clone());
    let mut fresh = filled(Some(&entry), &latest, &form.filled_in);
    fresh.fields = fields_of(&merged);
    Ok(fresh)
}
