//! Which file or folder a path names right now, so a folder that was deleted and made again can be told from the one it
//! replaced. Creation times cannot: Windows gives a file recreated within seconds its old one.

#![allow(
    unsafe_code,
    reason = "the file information call is only reachable through the OS"
)]

use std::path::Path;

/// The volume and the file's number on it. Two paths that name the same file have the same identity; a file made after
/// another was removed has a different one.
pub type Id = (u64, u64);

/// The identity of what `path` names (a link is not followed), or the reason it could not be read.
#[cfg(windows)]
pub fn of(path: &Path) -> std::io::Result<Id> {
    use std::os::windows::fs::OpenOptionsExt as _;
    use std::os::windows::io::AsRawHandle as _;

    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        GetFileInformationByHandle,
    };

    // No access is asked for, so a file that is in use or locked can still be looked at. The handle is not kept.
    let file = std::fs::OpenOptions::new()
        .access_mode(0)
        .share_mode(7)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    // SAFETY: an all-zero BY_HANDLE_FILE_INFORMATION is a valid value of this plain C struct.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: the handle is open for as long as `file` lives, and `info` is a valid place for the call to fill.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle().cast(), &raw mut info) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok((
        u64::from(info.dwVolumeSerialNumber),
        (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow),
    ))
}

/// The identity of what `path` names (a link is not followed), or the reason it could not be read.
#[cfg(unix)]
pub fn of(path: &Path) -> std::io::Result<Id> {
    use std::os::unix::fs::MetadataExt as _;

    let meta = std::fs::symlink_metadata(path)?;
    Ok((meta.dev(), meta.ino()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_made_again_is_not_the_folder_it_replaced() {
        let base = std::env::temp_dir().join(format!("viv-identity-{}", std::process::id()));
        let folder = base.join(".git");
        std::fs::create_dir_all(&folder).expect("folder");
        let first = of(&folder).expect("identity");
        assert_eq!(of(&folder).expect("again"), first);
        assert_eq!(of(&base.join(".git")).expect("same name"), first);
        std::fs::remove_dir(&folder).expect("removed");
        assert!(of(&folder).is_err());
        std::fs::create_dir(&folder).expect("recreated");
        assert_ne!(of(&folder).expect("new"), first);
        let _ = std::fs::remove_dir_all(&base);
    }
}
