//! Whether one of this program's windows is the one in front. The drawing library does not say when its window loses
//! focus, so the system is asked at the moment something would be notified.

use napi_derive::napi;

#[allow(dead_code)]
#[cfg(windows)]
fn ours_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let mut owner = 0;
    // SAFETY: both calls only read; a window that has gone leaves `owner` at nought, which is not this program.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&raw mut owner)) };
    owner == std::process::id()
}

#[allow(dead_code)]
/// Has notifications follow which window is in front. Only the app asks for this: under test nothing is shown on the
/// desktop. Elsewhere than Windows there are no notifications to follow it.
#[napi(catch_unwind)]
pub fn watch_window() {
    #[cfg(windows)]
    vivianne_host::notify::look_with(ours_in_front);
}
