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

/// Makes sure the app's main window is shown. A program started by another program that hides its children (a script
/// runner, say) has its first request to show a window overridden by the system, so the window exists and stays
/// hidden. Asking again is honoured. Says whether the main window is now visible; the interface asks until it is.
#[napi(catch_unwind)]
pub fn show_window() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{HWND, LPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible, SW_SHOW,
            SetForegroundWindow, ShowWindow,
        };
        use windows::core::BOOL;

        unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
            let mut owner = 0;
            // SAFETY: reads only; `found` is the `bool` `show_window` passed and outlives the enumeration.
            unsafe { GetWindowThreadProcessId(window, Some(&raw mut owner)) };
            if owner != std::process::id() {
                return true.into();
            }
            let mut class = [0u16; 64];
            // SAFETY: the buffer is ours and its length is given.
            let length = usize::try_from(unsafe { GetClassNameW(window, &mut class) }).unwrap_or(0);
            let name = String::from_utf16_lossy(&class[..length.min(class.len())]);
            // The command bar is its own window and stays hidden until its shortcut; the input-method windows are
            // not ours to show. The main window is the one the drawing library made.
            if name == "VivianneBar" || name.contains("IME") || name.contains("Ime") {
                return true.into();
            }
            // SAFETY: `found` points at the caller's `bool`; the window calls are valid for any handle.
            unsafe {
                if !IsWindowVisible(window).as_bool() {
                    let _ = ShowWindow(window, SW_SHOW);
                    let _ = SetForegroundWindow(window);
                }
                *(found.0 as *mut bool) |= IsWindowVisible(window).as_bool();
            }
            true.into()
        }

        let mut visible = false;
        // SAFETY: `each` only touches `visible` through the pointer for the length of this call.
        unsafe { EnumWindows(Some(each), LPARAM(&raw mut visible as isize)).ok() };
        visible
    }
    #[cfg(not(windows))]
    true
}
