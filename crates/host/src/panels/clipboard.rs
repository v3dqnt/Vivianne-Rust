//! Putting text on the clipboard, through the system's own program for it.

use std::io::Write;
use std::process::{Command, Stdio};

/// What the program is given. Windows' `clip` reads bytes in the system's code page unless they start with the mark
/// that says UTF-16.
fn bytes(text: &str, windows: bool) -> Vec<u8> {
    if windows && !text.is_ascii() {
        std::iter::once(0xFEFF)
            .chain(text.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect()
    } else {
        text.as_bytes().to_vec()
    }
}

fn program() -> Command {
    if cfg!(windows) {
        // Named in full, so that nothing else called `clip` is run.
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        Command::new(
            std::path::Path::new(&system)
                .join("System32")
                .join("clip.exe"),
        )
    } else if cfg!(target_os = "macos") {
        Command::new("/usr/bin/pbcopy")
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        Command::new("wl-copy")
    } else {
        let mut x = Command::new("xclip");
        x.args(["-selection", "clipboard"]);
        x
    }
}

/// Puts `text` on the clipboard. Blocking.
///
/// # Errors
/// When the system's program cannot be run or refuses.
pub fn copy(text: &str) -> Result<(), String> {
    let failed = |why: std::io::Error| format!("Couldn't copy: {why}");
    let mut command = program();
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // No console window of its own.
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(failed)?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&bytes(text, cfg!(windows)))
            .map_err(failed)?;
    }
    let ended = child.wait().map_err(failed)?;
    if ended.success() {
        Ok(())
    } else {
        Err(format!("Couldn't copy: {ended}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text_goes_as_it_is_and_any_other_marked_as_utf16() {
        assert_eq!(bytes("AB-12", true), b"AB-12");
        assert_eq!(bytes("h\u{e9}", true), [0xFF, 0xFE, b'h', 0, 0xE9, 0]);
        assert_eq!(bytes("h\u{e9}", false), "h\u{e9}".as_bytes());
    }
}
