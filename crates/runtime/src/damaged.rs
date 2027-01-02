//! Reading a file that is about to be written back. A store that took "cannot be read" for "empty" would then save
//! that emptiness over the person's data.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

/// What `path` holds, for a caller that will save over it. A missing file is empty. One that does not parse is set
/// aside first (see [`set_aside`]).
///
/// # Errors
/// The file is there and cannot be read, or cannot be set aside: the caller must not save.
pub fn read_to_change<T: DeserializeOwned + Default>(path: &Path) -> Result<T, String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(T::default()),
        Err(e) => return Err(format!("{} cannot be read: {e}", path.display())),
    };
    if let Ok(value) = serde_json::from_slice(&bytes) {
        Ok(value)
    } else {
        set_aside(path)?;
        Ok(T::default())
    }
}

/// Moves `path` to `<name>.damaged` beside it, or `.damaged-2` and so on: an earlier kept copy is never replaced.
///
/// # Errors
/// It cannot be moved; it is then still where it was.
pub fn set_aside(path: &Path) -> Result<PathBuf, String> {
    let failed =
        |e: io::Error| format!("{} is damaged and cannot be set aside: {e}", path.display());
    let mut n = 1_u32;
    let aside = loop {
        let mut name = path.as_os_str().to_owned();
        name.push(".damaged");
        if n > 1 {
            name.push(format!("-{n}"));
        }
        let aside = PathBuf::from(name);
        // A rename would replace what is there, so the name must be free.
        if !aside.try_exists().map_err(failed)? {
            break aside;
        }
        n += 1;
    };
    std::fs::rename(path, &aside).map_err(failed)?;
    vivianne_core::debuglog::log(
        "app",
        format!(
            "{} was damaged and is kept as {}",
            path.display(),
            aside.display()
        ),
    );
    Ok(aside)
}
