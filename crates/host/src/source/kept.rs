//! What the Changes, Reviews and Issues pages keep between launches: ticks of viewed files, dismissed findings, the
//! comments of a pending review, drafts. The pages choose what to put in; this holds it, capped, in one file under
//! `~/.viv/client`, never in the repository. A file in a newer format is read but never rewritten (R3.5).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Names kept at most: the longest unused go first.
const MOST_SCOPES: usize = 300;
/// One name's text, as JSON, at most.
const MOST_BYTES: usize = 64 * 1024;
const MOST_NAME: usize = 240;

#[derive(Debug, Default, Serialize, Deserialize)]
struct Saved {
    #[serde(default)]
    scopes: BTreeMap<String, Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    at: u64,
    value: Value,
}

static WRITING: Mutex<()> = Mutex::new(());

fn file() -> std::path::PathBuf {
    vivianne_ai::paths::viv_home_path(&["client", "developer-pages.json"])
}

fn load(path: &Path) -> Result<Saved, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map_err(|_| "The saved page state cannot be read, so it is left as it is.".to_owned()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Saved::default()),
        Err(error) => Err(error.to_string()),
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn named(scope: &str) -> Result<(), String> {
    if scope.is_empty() || scope.len() > MOST_NAME || scope.chars().any(char::is_control) {
        return Err("That is not a name this can keep.".to_owned());
    }
    Ok(())
}

/// What is kept under `scope`; null when nothing is.
///
/// # Errors
/// The name is not one, or the file cannot be read.
pub fn get_at(path: &Path, scope: &str) -> Result<Value, String> {
    named(scope)?;
    Ok(load(path)?
        .scopes
        .remove(scope)
        .map_or(Value::Null, |entry| entry.value))
}

/// Keeps `value` under `scope`; null forgets it.
///
/// # Errors
/// The name is not one, there is too much to keep, or the file cannot be read or written.
pub fn put_at(path: &Path, scope: &str, value: Value) -> Result<(), String> {
    named(scope)?;
    let _one = WRITING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut saved = load(path)?;
    if value.is_null() {
        saved.scopes.remove(scope);
    } else {
        let size = serde_json::to_string(&value).map_or(usize::MAX, |t| t.len());
        if size > MOST_BYTES {
            return Err("There is too much to keep here.".to_owned());
        }
        saved
            .scopes
            .insert(scope.to_owned(), Entry { at: now(), value });
    }
    while saved.scopes.len() > MOST_SCOPES {
        let oldest = saved
            .scopes
            .iter()
            .min_by_key(|(_, entry)| entry.at)
            .map(|(name, _)| name.clone());
        match oldest {
            Some(name) => saved.scopes.remove(&name),
            None => break,
        };
    }
    vivianne_ai::paths::write_json_atomic(path, &saved)
}

/// # Errors
/// As [`get_at`].
pub fn get(scope: &str) -> Result<Value, String> {
    get_at(&file(), scope)
}

/// # Errors
/// As [`put_at`].
pub fn put(scope: &str, value: Value) -> Result<(), String> {
    put_at(&file(), scope, value)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("viv-kept-{}", uuid::Uuid::new_v4().simple()))
    }

    #[test]
    fn what_is_kept_comes_back_and_null_forgets_it() {
        let path = dir().join("p.json");
        assert_eq!(get_at(&path, "viewed a").unwrap(), Value::Null);
        put_at(&path, "viewed a", json!({"x.rs": "1"})).unwrap();
        assert_eq!(get_at(&path, "viewed a").unwrap(), json!({"x.rs": "1"}));
        put_at(&path, "viewed a", Value::Null).unwrap();
        assert_eq!(get_at(&path, "viewed a").unwrap(), Value::Null);
        assert!(!path.with_extension("tmp").exists());
    }

    #[test]
    fn too_much_a_bad_name_and_an_unreadable_file_are_refused_and_nothing_is_overwritten() {
        let path = dir().join("p.json");
        let big = json!("x".repeat(MOST_BYTES + 1));
        assert!(put_at(&path, "a", big).is_err());
        assert!(put_at(&path, "", json!(1)).is_err());
        assert!(put_at(&path, "a\nb", json!(1)).is_err());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{ not json from a newer version").unwrap();
        assert!(put_at(&path, "a", json!(1)).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{ not json from a newer version"
        );
    }

    #[test]
    fn the_oldest_names_go_first_when_there_are_too_many() {
        let path = dir().join("p.json");
        for n in 0..(MOST_SCOPES + 5) {
            put_at(&path, &format!("n{n}"), json!(n)).unwrap();
        }
        let saved = load(&path).unwrap();
        assert_eq!(saved.scopes.len(), MOST_SCOPES);
    }
}
