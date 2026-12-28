//! Shuts this process off from everything else of its own user, for a rented cloud machine that holds keys in memory.

/// Makes this process unreadable: no other process of its user, and no file tool in it, can open its memory,
/// environment or open files. Refuses unless it was started unable to gain rights (`setpriv --no-new-privs`), since
/// `sudo` would undo the rest.
///
/// # Errors
/// It could not be done, or it was not started that way. Nothing secret may then be read in.
#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
pub fn seal() -> Result<(), String> {
    // SAFETY: both calls take whole numbers only.
    let (hidden, no_new) = unsafe {
        (
            libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0),
            libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0),
        )
    };
    if hidden != 0 {
        return Err(
            "This process could not be hidden from others, so it takes no keys.".to_owned(),
        );
    }
    if no_new != 1 {
        return Err(
            "Start this with `setpriv --no-new-privs`, so nothing it runs can use sudo.".to_owned(),
        );
    }
    Ok(())
}

/// Only Linux machines are rented.
///
/// # Errors
/// Always.
#[cfg(not(target_os = "linux"))]
pub fn seal() -> Result<(), String> {
    Err("Only a Linux machine can be rented.".to_owned())
}
