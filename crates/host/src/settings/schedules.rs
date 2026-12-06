//! The same task calls on the app's own store, for the add-on.

use vivianne_runtime::schedule::store::Store;

use super::tasks::{self, form};

/// # Errors
/// An unknown state, or a store that cannot be read.
pub fn list(filter: Option<&str>, query: &str) -> Result<tasks::List, String> {
    tasks::list_in(
        &Store::standard(),
        tasks::wanted(filter)?,
        query,
        tasks::now(),
    )
}

/// # Errors
/// See [`form::open_in`].
pub fn open(id: Option<&str>) -> Result<form::Form, String> {
    form::open_in(&Store::standard(), id, tasks::now())
}

/// # Errors
/// See [`form::savable_in`].
pub fn savable(form: &form::Form) -> Result<bool, String> {
    form::savable_in(&Store::standard(), form, tasks::now())
}

/// # Errors
/// See [`form::save_in`].
pub fn save(form: &form::Form) -> Result<form::Form, String> {
    form::save_in(&Store::standard(), form, tasks::now())
}

/// # Errors
/// See [`form::review_in`].
pub fn review(form: &form::Form) -> Result<form::Form, String> {
    form::review_in(&Store::standard(), form)
}

/// # Errors
/// See [`tasks::set_active_in`].
pub fn set_active(id: &str, active: bool, seen: i64) -> Result<(), String> {
    tasks::set_active_in(&Store::standard(), id, active, seen, tasks::now())
}

/// # Errors
/// See [`tasks::delete_in`].
pub fn delete(id: &str) -> Result<(), String> {
    tasks::delete_in(&Store::standard(), id)
}

/// # Errors
/// See [`tasks::clear_ended_in`].
pub fn clear_ended() -> Result<usize, String> {
    tasks::clear_ended_in(&Store::standard(), tasks::now())
}
