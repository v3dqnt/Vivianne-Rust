//! Compressed bytes for what is kept in bulk (context files of old threads, training records): zstd, with a checksum,
//! and a cap on what unpacking may produce so a damaged or hostile file cannot fill the memory.

/// Level 12: noticeably smaller than the default on text, and still fast enough for a chore that runs when idle.
const LEVEL: i32 = 12;

/// The bytes, compressed.
///
/// # Errors
/// When the compressor fails.
pub fn pack(bytes: &[u8]) -> Result<Vec<u8>, String> {
    zstd::bulk::compress(bytes, LEVEL).map_err(|e| e.to_string())
}

/// The bytes as they were before [`pack`], at most `max` of them.
///
/// # Errors
/// When the data is damaged or would unpack to more than `max`.
pub fn unpack(bytes: &[u8], max: usize) -> Result<Vec<u8>, String> {
    zstd::bulk::decompress(bytes, max).map_err(|e| format!("cannot be unpacked: {e}"))
}

/// The bytes as lower-case hex.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// Writes `bytes` to `path` whole or not at all.
///
/// # Errors
/// When the file cannot be written.
pub fn write_file(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_packed_comes_back_and_a_cap_is_kept() {
        let text = "a conversation ".repeat(500).into_bytes();
        let packed = pack(&text).unwrap();
        assert!(packed.len() < text.len() / 10);
        assert_eq!(unpack(&packed, text.len()).unwrap(), text);
        assert!(unpack(&packed, 100).is_err());
        assert!(unpack(b"not zstd", 100).is_err());
    }
}
