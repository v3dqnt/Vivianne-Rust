//! The calls into Windows: the one place in the pointer crates with `unsafe`. Each block says why it holds. Nothing
//! here is unit tested (it would move the real mouse); the logic around it is, through `vivianne_pointer::exec`.

// The Windows API takes small fixed-size integers and raw pointers; the casts are of constants and screen sizes.
#![allow(
    unsafe_code,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::borrow_as_ptr
)]

use std::mem::size_of;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, HALFTONE, ReleaseDC, SRCCOPY,
    SelectObject, SetStretchBltMode, StretchBlt,
};
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, UnregisterHotKey,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_RIGHTDOWN,
    MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, SendInput, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId,
    MSG, PostThreadMessageW, SM_CXSCREEN, SM_CYSCREEN, SetCursorPos, WM_HOTKEY, WM_QUIT,
};
use windows::core::PWSTR;

use vivianne_pointer::exec::{Button, Driver};
use vivianne_pointer::frame;
use vivianne_pointer::screen::Bounds;
use vivianne_pointer::vision::Shot;

use crate::apps::WindowsApps;
use crate::keys;

/// The size the screen is looked at when asking whether it changed: small, so it is quick.
const LOOK_WIDTH: i32 = 96;
const LOOK_HEIGHT: i32 = 54;

/// The primary display, the mouse and the keyboard.
#[derive(Debug, Default)]
pub struct WindowsDriver {
    last_look: Vec<u8>,
}

impl WindowsDriver {
    #[must_use]
    pub fn new() -> WindowsDriver {
        WindowsDriver::default()
    }
}

fn send(inputs: &[INPUT]) {
    // SAFETY: `inputs` is a valid slice of fully initialised INPUT structs and the size passed is the size of one.
    unsafe {
        SendInput(inputs, size_of::<INPUT>() as i32);
    }
}

fn mouse(
    flags: windows::Win32::UI::Input::KeyboardAndMouse::MOUSE_EVENT_FLAGS,
    data: i32,
) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx: 0,
                dy: 0,
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk),
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn pause(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// The screen as a small BGRA picture, or empty if it could not be read.
fn look() -> Vec<u8> {
    capture(LOOK_WIDTH, LOOK_HEIGHT)
}

/// The screen as a BGRA picture of this size, or empty if it could not be read.
fn capture(width: i32, height: i32) -> Vec<u8> {
    // SAFETY: every handle is created here, used only inside this function and released before it returns; the buffer
    // passed to GetDIBits is exactly the size the bitmap header describes.
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Vec::new();
        }
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        let old = SelectObject(memory, bitmap.into());
        SetStretchBltMode(memory, HALFTONE);
        let drawn = StretchBlt(
            memory,
            0,
            0,
            width,
            height,
            Some(screen),
            0,
            0,
            GetSystemMetrics(SM_CXSCREEN),
            GetSystemMetrics(SM_CYSCREEN),
            SRCCOPY,
        )
        .as_bool();
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let rows = GetDIBits(
            memory,
            bitmap,
            0,
            height as u32,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        SelectObject(memory, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        if drawn && rows != 0 {
            pixels
        } else {
            Vec::new()
        }
    }
}

impl Driver for WindowsDriver {
    fn bounds(&self) -> Bounds {
        // SAFETY: GetSystemMetrics has no preconditions.
        let (width, height) =
            unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
        Bounds {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    fn cursor(&self) -> (f64, f64) {
        let mut point = POINT::default();
        // SAFETY: `point` is a valid, writable POINT.
        let _ = unsafe { GetCursorPos(&mut point) };
        (f64::from(point.x), f64::from(point.y))
    }

    /// Not known without reading the accessibility tree, so every click is the person's to approve until that is wired.
    fn item_at(&self, _point: (i32, i32)) -> Option<String> {
        None
    }

    fn app(&self) -> Option<String> {
        // SAFETY: the window and process handles come from Windows for this call only; the process handle is closed,
        // and the name buffer is as long as the length we pass.
        unsafe {
            let window = GetForegroundWindow();
            let mut pid = 0u32;
            GetWindowThreadProcessId(window, Some(&mut pid));
            if pid == 0 {
                return None;
            }
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 520];
            let mut length = buffer.len() as u32;
            let named = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut length,
            )
            .is_ok();
            let _ = CloseHandle(process);
            let path = String::from_utf16_lossy(&buffer[..length as usize]);
            named.then(|| path.rsplit(['\\', '/']).next().unwrap_or(&path).to_owned())
        }
    }

    fn move_to(&mut self, point: (i32, i32)) {
        // SAFETY: SetCursorPos has no preconditions.
        let _ = unsafe { SetCursorPos(point.0, point.1) };
        pause(15);
    }

    fn click(&mut self, point: (i32, i32), button: Button, count: u8) {
        // SAFETY: SetCursorPos has no preconditions.
        let _ = unsafe { SetCursorPos(point.0, point.1) };
        let (down, up) = match button {
            Button::Left => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
            Button::Right => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        };
        for _ in 0..count {
            send(&[mouse(down, 0), mouse(up, 0)]);
        }
    }

    fn scroll(&mut self, dy: i64) {
        // Positive is down, which the wheel reports as negative.
        let amount = i32::try_from(-dy).unwrap_or(0);
        send(&[mouse(MOUSEEVENTF_WHEEL, amount)]);
    }

    fn press(&mut self, chord: &str) {
        let Some(codes) = keys::chord(chord) else {
            return;
        };
        let down: Vec<INPUT> = codes
            .iter()
            .map(|&vk| key(vk, 0, KEYBD_EVENT_FLAGS(0)))
            .collect();
        let up: Vec<INPUT> = codes
            .iter()
            .rev()
            .map(|&vk| key(vk, 0, KEYEVENTF_KEYUP))
            .collect();
        send(&down);
        send(&up);
    }

    fn type_text(&mut self, text: &str) {
        for unit in keys::units(text) {
            send(&[
                key(0, unit, KEYEVENTF_UNICODE),
                key(0, unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]);
            pause(15);
        }
        pause(55);
    }

    fn open(&mut self, app: &str) -> bool {
        let Some(target) = WindowsApps::launch(app) else {
            return false;
        };
        let before = self.app();
        // `start` hands the fixed target to the shell; the empty string is the window title it would otherwise eat.
        if std::process::Command::new("cmd")
            .args(["/C", "start", "", target])
            .spawn()
            .is_err()
        {
            return false;
        }
        // Wait up to three seconds for the foreground program to be a different one. Typing before then would land in
        // whatever the person had open.
        for _ in 0..30 {
            pause(100);
            let now = self.app();
            if now.is_some() && now != before {
                pause(220);
                return true;
            }
        }
        false
    }

    fn pause(&mut self, ms: u64) {
        pause(ms);
    }

    fn screenshot(&mut self) -> Option<Shot> {
        let (screen_w, screen_h) = {
            let b = self.bounds();
            (b.width.max(1), b.height.max(1))
        };
        // 640 on the long edge, as the local model was tuned for.
        let scale = 640.0 / f64::from(screen_w.max(screen_h));
        let width = (f64::from(screen_w) * scale).round().max(1.0) as i32;
        let height = (f64::from(screen_h) * scale).round().max(1.0) as i32;
        let bgra = capture(width, height);
        if bgra.is_empty() {
            return None;
        }
        let mut rgb = Vec::with_capacity(bgra.len() / 4 * 3);
        for pixel in bgra.chunks_exact(4) {
            rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        let mut bytes = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 78)
            .encode(
                &rgb,
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgb8,
            )
            .ok()?;
        Some(Shot {
            width: width as u32,
            height: height as u32,
            media_type: "image/jpeg".to_owned(),
            bytes,
        })
    }

    fn look(&mut self) {
        self.last_look = look();
    }

    fn changed(&mut self) -> bool {
        let before = std::mem::take(&mut self.last_look);
        let first = look();
        // Nothing to compare with, or the screen could not be read: say it changed rather than stop a run for nothing.
        if before.is_empty() || first.is_empty() || frame::differs(&before, &first) {
            return true;
        }
        // Looked again once, in case the app was slow to draw.
        pause(120);
        frame::differs(&first, &look())
    }
}

/// A shortcut that works from any program. Stops listening when dropped.
#[derive(Debug)]
pub struct Hotkey {
    thread: u32,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Hotkey {
    /// Listens for `chord` (like "Ctrl+Space") and calls `on_press` on each press, from a thread of its own.
    ///
    /// # Errors
    /// The chord is not a global shortcut, or another program already holds it.
    pub fn listen(chord: &str, on_press: impl Fn() + Send + 'static) -> Result<Hotkey, String> {
        let (mods, vk) = keys::hotkey(chord)
            .ok_or_else(|| format!("'{chord}' is not a shortcut (needs a modifier and a key)"))?;
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            // SAFETY: registering and receiving messages for this thread only; the id is unique within it, and the
            // shortcut is released before the thread ends.
            unsafe {
                let thread = GetCurrentThreadId();
                let registered = RegisterHotKey(None, 1, HOT_KEY_MODIFIERS(mods), u32::from(vk));
                let failed = registered.is_err();
                let _ = tx.send(registered.map(|()| thread).map_err(|e| e.to_string()));
                if failed {
                    return;
                }
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).as_bool() {
                    if message.message == WM_HOTKEY {
                        on_press();
                    }
                    if message.message == WM_QUIT {
                        break;
                    }
                }
                let _ = UnregisterHotKey(None, 1);
            }
        });
        match rx.recv() {
            Ok(Ok(thread)) => Ok(Hotkey {
                thread,
                worker: Some(worker),
            }),
            Ok(Err(why)) => Err(format!("{chord} is held by another program ({why})")),
            Err(_) => Err("the shortcut thread stopped".to_owned()),
        }
    }
}

impl Drop for Hotkey {
    fn drop(&mut self) {
        // SAFETY: the thread id is the listener's own; a quit message ends its loop.
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM::default(), LPARAM::default());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
