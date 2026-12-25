//! The command bar's window: a small box that comes up on top of whatever is open when the shortcut is pressed. A plain
//! Win32 window, so it works over every program and does not need Vivianne's own window to be open. Like `win.rs`, it
//! is the part that cannot be unit tested; what runs behind it is (`vivianne_runtime::bar`).

#![allow(
    unsafe_code,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::borrow_as_ptr
)]

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc::{Sender, channel};

use vivianne_pointer::bar::{Event, Surface};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, CreateSolidBrush, DEFAULT_CHARSET,
    FW_NORMAL, HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, SetBkColor, SetTextColor,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Controls::SetWindowTheme;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, RegisterHotKey, SetFocus, UnregisterHotKey, VK_ESCAPE, VK_RETURN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BS_PUSHBUTTON, CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, ES_AUTOHSCROLL, GWLP_USERDATA, GWLP_WNDPROC, GetMessageW, GetParent,
    GetSystemMetrics, GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, HMENU, HWND_TOPMOST,
    IsWindowVisible, MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SM_CXSCREEN,
    SM_CYSCREEN, SW_HIDE, SW_SHOW, SWP_NOACTIVATE, SendMessageW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_APP, WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_HOTKEY, WM_KEYDOWN, WM_SETFONT, WNDCLASSEXW, WNDPROC, WS_CHILD,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

use crate::keys;

const WIDTH: i32 = 660;
const HEIGHT: i32 = 124;
/// Colours are 0x00BBGGRR: a near-black page, a step lighter field, warm white words, grey for the status.
const PAGE: u32 = 0x001c_1816;
const FIELD: u32 = 0x0029_2420;
const INK: u32 = 0x00f2_eeea;
const MUTED: u32 = 0x009a_928c;
const LINE: u32 = 0x0044_3e3a;
const EM_SETMARGINS: u32 = 0x00d3;
const SHOW: u32 = WM_APP + 1;
const HIDE: u32 = WM_APP + 2;
const SAY: u32 = WM_APP + 3;
const ASK: u32 = WM_APP + 4;
const ALLOW: usize = 3;
const DENY: usize = 4;

/// The window's parts and where its events go. Owned by the window thread, reached through the window's user data.
struct Ui {
    events: Sender<Event>,
    edit: HWND,
    status: HWND,
    allow: HWND,
    deny: HWND,
    page: HBRUSH,
    field: HBRUSH,
}

/// The edit box's own window procedure, which Enter and Escape are taken from.
static EDIT_PROC: AtomicIsize = AtomicIsize::new(0);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn set_text(window: HWND, text: &str) {
    let text = wide(text);
    // SAFETY: `text` is a null-terminated UTF-16 string that lives through the call.
    unsafe {
        let _ = SetWindowTextW(window, PCWSTR(text.as_ptr()));
    }
}

fn read_text(window: HWND) -> String {
    // SAFETY: the buffer is one longer than the text, as GetWindowTextW wants.
    unsafe {
        let length = GetWindowTextLengthW(window).max(0) as usize;
        let mut buffer = vec![0u16; length + 1];
        let got = GetWindowTextW(window, &mut buffer).max(0) as usize;
        String::from_utf16_lossy(&buffer[..got])
    }
}

fn ui_of<'a>(window: HWND) -> Option<&'a Ui> {
    // SAFETY: the user data is either null or the `Ui` boxed in `run`, which outlives every message of the window.
    unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Ui).as_ref() }
}

fn show(window: HWND, ui: &Ui) {
    // SAFETY: plain window calls on windows this thread made.
    unsafe {
        let (screen_w, screen_h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let _ = SetWindowPos(
            window,
            Some(HWND_TOPMOST),
            (screen_w - WIDTH) / 2,
            screen_h / 4,
            WIDTH,
            HEIGHT,
            SWP_NOACTIVATE,
        );
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let _ = SetFocus(Some(ui.edit));
    }
}

fn hide(window: HWND) {
    // SAFETY: plain window call.
    unsafe {
        let _ = ShowWindow(window, SW_HIDE);
    }
}

fn asking(ui: &Ui, on: bool) {
    let how = if on { SW_SHOW } else { SW_HIDE };
    // SAFETY: plain window calls on child windows this thread made.
    unsafe {
        let _ = ShowWindow(ui.allow, how);
        let _ = ShowWindow(ui.deny, how);
    }
}

unsafe fn edit_inner(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: the old procedure was saved from this very window; the parent and its data are ours.
    unsafe {
        let parent = GetParent(window).unwrap_or_default();
        if message == WM_KEYDOWN
            && let Some(ui) = ui_of(parent)
        {
            if wparam.0 == usize::from(VK_RETURN.0) {
                let text = read_text(window);
                if !text.trim().is_empty() {
                    set_text(window, "");
                    asking(ui, false);
                    let _ = ui.events.send(Event::Submit(text));
                }
                return LRESULT(0);
            }
            if wparam.0 == usize::from(VK_ESCAPE.0) {
                let _ = ui.events.send(Event::Stop);
                hide(parent);
                return LRESULT(0);
            }
        }
        // Enter and Escape also arrive as characters, which would beep.
        if message == WM_CHAR && (wparam.0 == 13 || wparam.0 == 27) {
            return LRESULT(0);
        }
        let old: WNDPROC = std::mem::transmute::<isize, WNDPROC>(EDIT_PROC.load(Ordering::SeqCst));
        CallWindowProcW(old, window, message, wparam, lparam)
    }
}

unsafe fn window_inner(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: messages for a window this thread made; boxed payloads below were made by the matching `Surface` call.
    unsafe {
        match message {
            WM_HOTKEY => {
                if IsWindowVisible(window).as_bool() {
                    hide(window);
                } else if let Some(ui) = ui_of(window) {
                    show(window, ui);
                }
                LRESULT(0)
            }
            SHOW => {
                if let Some(ui) = ui_of(window) {
                    show(window, ui);
                }
                LRESULT(0)
            }
            HIDE => {
                hide(window);
                LRESULT(0)
            }
            SAY => {
                let text = Box::from_raw(lparam.0 as *mut String);
                if let Some(ui) = ui_of(window) {
                    asking(ui, false);
                    set_text(ui.status, &text);
                }
                LRESULT(0)
            }
            ASK => {
                let question = Box::from_raw(lparam.0 as *mut String);
                if let Some(ui) = ui_of(window) {
                    set_text(ui.status, &question);
                    asking(ui, true);
                    show(window, ui);
                }
                LRESULT(0)
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
                let Some(ui) = ui_of(window) else {
                    return DefWindowProcW(window, message, wparam, lparam);
                };
                let hdc = HDC(wparam.0 as *mut _);
                let is_field = HWND(lparam.0 as *mut _) == ui.edit;
                SetTextColor(hdc, COLORREF(if is_field { INK } else { MUTED }));
                SetBkColor(hdc, COLORREF(if is_field { FIELD } else { PAGE }));
                LRESULT(if is_field { ui.field.0 } else { ui.page.0 } as isize)
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xFFFF;
                if (id == ALLOW || id == DENY)
                    && let Some(ui) = ui_of(window)
                {
                    asking(ui, false);
                    let _ = ui.events.send(Event::Answer(id == ALLOW));
                    let _ = SetFocus(Some(ui.edit));
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(window);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, wparam, lparam),
        }
    }
}

/// A panic must not unwind out of a window procedure: the system would end the whole program. Whatever went wrong, the
/// message is left to the default handling and the program goes on.
unsafe extern "system" fn edit_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the same call with the same arguments the system gave.
    std::panic::catch_unwind(|| unsafe { edit_inner(window, message, wparam, lparam) })
        .unwrap_or(LRESULT(0))
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // SAFETY: the same call with the same arguments the system gave.
    std::panic::catch_unwind(|| unsafe { window_inner(window, message, wparam, lparam) })
        .unwrap_or(LRESULT(0))
}

/// The window thread: makes the window, takes the shortcut, and runs messages until the window is destroyed.
#[allow(clippy::too_many_lines)] // one window, built top to bottom
fn run(chord: (u32, u16), events: Sender<Event>, ready: &Sender<Result<(isize, u32), String>>) {
    // SAFETY: everything created here belongs to this thread and is destroyed with the window; the `Ui` box is leaked
    // into the window's user data and reclaimed after the message loop ends.
    unsafe {
        let module = GetModuleHandleW(None).unwrap_or_default();
        let instance = HINSTANCE(module.0);
        let class = w!("VivianneBar");
        let page = CreateSolidBrush(COLORREF(PAGE));
        let field = CreateSolidBrush(COLORREF(FIELD));
        let registered = RegisterClassExW(&WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class,
            hbrBackground: page,
            ..Default::default()
        });
        if registered == 0 {
            let _ = ready.send(Err("could not register the bar's window".into()));
            return;
        }
        let window = match CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            class,
            w!("Vivianne"),
            WS_POPUP,
            0,
            0,
            WIDTH,
            HEIGHT,
            None,
            None,
            Some(instance),
            None,
        ) {
            Ok(window) => window,
            Err(e) => {
                let _ = ready.send(Err(format!("could not make the bar's window: {e}")));
                return;
            }
        };
        let child = |class: PCWSTR,
                     style: u32,
                     x: i32,
                     y: i32,
                     width: i32,
                     height: i32,
                     id: usize,
                     visible: bool| {
            let shown = if visible { WS_VISIBLE } else { WINDOW_STYLE(0) };
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                w!(""),
                WINDOW_STYLE(style) | WS_CHILD | shown,
                x,
                y,
                width,
                height,
                Some(window),
                Some(HMENU(id as *mut _)),
                Some(instance),
                None,
            )
            .unwrap_or_default()
        };
        let edit = child(
            w!("EDIT"),
            WS_TABSTOP.0 | ES_AUTOHSCROLL as u32,
            14,
            14,
            WIDTH - 28,
            34,
            1,
            true,
        );
        let status = child(w!("STATIC"), 0, 18, 58, WIDTH - 36, 20, 2, true);
        let allow = child(
            w!("BUTTON"),
            WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
            14,
            86,
            92,
            28,
            ALLOW,
            false,
        );
        let deny = child(
            w!("BUTTON"),
            WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
            114,
            86,
            92,
            28,
            DENY,
            false,
        );
        set_text(allow, "Allow");
        set_text(deny, "Deny");
        set_text(
            status,
            "Tell Vivianne what to do on this computer. Enter sends, Esc stops.",
        );
        let face = |height: i32| -> HFONT {
            CreateFontW(
                height,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            )
        };
        let (large, small) = (face(-20), face(-14));
        for (part, font) in [
            (edit, large),
            (status, small),
            (allow, small),
            (deny, small),
        ] {
            SendMessageW(
                part,
                WM_SETFONT,
                Some(WPARAM(font.0 as usize)),
                Some(LPARAM(1)),
            );
        }
        // Room around the words in the field, and the system's own dark drawing for the buttons.
        SendMessageW(
            edit,
            EM_SETMARGINS,
            Some(WPARAM(3)),
            Some(LPARAM(0x000c_000c)),
        );
        for button in [allow, deny] {
            let _ = SetWindowTheme(button, w!("DarkMode_Explorer"), PCWSTR::null());
        }
        // Rounded corners and a hairline, where the system draws them (Windows 11); nothing happens elsewhere.
        let set = |what, value: u32| {
            let _ = DwmSetWindowAttribute(
                window,
                what,
                (&raw const value).cast(),
                std::mem::size_of::<u32>() as u32,
            );
        };
        set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND.0 as u32);
        set(DWMWA_BORDER_COLOR, LINE);
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, 1);
        let old = SetWindowLongPtrW(
            edit,
            GWLP_WNDPROC,
            edit_proc as unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT as usize
                as isize,
        );
        EDIT_PROC.store(old, Ordering::SeqCst);
        let ui = Box::into_raw(Box::new(Ui {
            events,
            edit,
            status,
            allow,
            deny,
            page,
            field,
        }));
        SetWindowLongPtrW(window, GWLP_USERDATA, ui as isize);
        if let Err(e) = RegisterHotKey(
            Some(window),
            1,
            HOT_KEY_MODIFIERS(chord.0),
            u32::from(chord.1),
        ) {
            let _ = DestroyWindow(window);
            drop(Box::from_raw(ui));
            let _ = ready.send(Err(format!(
                "the shortcut is held by another program ({e})"
            )));
            return;
        }
        let _ = ready.send(Ok((window.0 as isize, GetCurrentThreadId())));
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        let _ = UnregisterHotKey(Some(window), 1);
        drop(Box::from_raw(ui));
    }
}

/// The bar. Dropping it closes the window and releases the shortcut.
#[derive(Debug)]
pub struct Bar {
    window: isize,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Bar {
    /// Makes the (hidden) bar and takes `chord` (like "Ctrl+Space") from every program. What the person does in it
    /// arrives on `events`.
    ///
    /// # Errors
    /// The chord is not a shortcut, another program holds it, or the window could not be made.
    pub fn start(chord: &str, events: Sender<Event>) -> Result<Bar, String> {
        let keys = keys::hotkey(chord)
            .ok_or_else(|| format!("'{chord}' is not a shortcut (needs a modifier and a key)"))?;
        let (ready_tx, ready_rx) = channel();
        let worker = std::thread::spawn(move || run(keys, events, &ready_tx));
        match ready_rx.recv() {
            Ok(Ok((window, _thread))) => Ok(Bar {
                window,
                worker: Some(worker),
            }),
            Ok(Err(why)) => Err(why),
            Err(_) => Err("the bar's thread stopped".to_owned()),
        }
    }

    fn post(&self, message: u32, lparam: isize) {
        // SAFETY: posting to a window handle; if the window is gone the post fails and a boxed payload is leaked, which is
        // a few bytes at shutdown.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.window as *mut _)),
                message,
                WPARAM(0),
                LPARAM(lparam),
            );
        }
    }
}

impl Surface for Bar {
    fn show(&self) {
        self.post(SHOW, 0);
    }
    fn hide(&self) {
        self.post(HIDE, 0);
    }
    fn say(&self, text: &str) {
        self.post(SAY, Box::into_raw(Box::new(text.to_owned())) as isize);
    }
    fn ask(&self, what: &str, hand: bool) {
        let why = if hand {
            " (could cost something, or the control is unnamed)"
        } else {
            ""
        };
        self.post(
            ASK,
            Box::into_raw(Box::new(format!("Allow {what}?{why}"))) as isize,
        );
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        self.post(WM_CLOSE, 0);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
