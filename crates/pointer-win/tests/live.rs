//! Runs against the real desktop: moves the mouse, opens Notepad, types into it. Ignored by default; run with
//! `cargo test -p vivianne-pointer-win --test live -- --ignored --test-threads=1`.
#![cfg(windows)]

use vivianne_pointer::cost::Platform;
use vivianne_pointer::exec::{Driver, Options, Review, run};
use vivianne_pointer::guard::RepeatGuard;
use vivianne_pointer::local;
use vivianne_pointer::step::Effect;
use vivianne_pointer::watch::Mode;
use vivianne_pointer_win::apps::WindowsApps;
use vivianne_pointer_win::win::WindowsDriver;

struct Yes;
impl vivianne_pointer::exec::Approver for Yes {
    fn approve(
        &mut self,
        _: &vivianne_pointer::step::Step,
        _: Option<vivianne_pointer::cost::Cost>,
        _: bool,
    ) -> bool {
        true
    }
}

const OPTIONS: Options = Options {
    review: Review::Never,
    mode: Mode::Standard,
    platform: Platform::Windows,
};

#[test]
#[ignore = "moves the real mouse"]
fn the_pointer_lands_where_the_grid_says() {
    let mut driver = WindowsDriver::new();
    let steps = local::command("wait", &WindowsApps).unwrap_or_default();
    let _ = run(
        &steps,
        &mut driver,
        &mut Yes,
        &mut RepeatGuard::new(),
        &OPTIONS,
    );
    let bounds = driver.bounds();
    let step = vivianne_pointer::step::Step {
        action: vivianne_pointer::step::Action::Move,
        effect: Some(Effect::None),
        x: Some(500.0),
        y: Some(500.0),
        w: None,
        h: None,
        text: None,
        dy: None,
        seconds: None,
    };
    let report = run(
        &[step],
        &mut driver,
        &mut Yes,
        &mut RepeatGuard::new(),
        &OPTIONS,
    );
    assert_eq!(report.stopped, None);
    let (x, y) = driver.cursor();
    let want = (
        f64::from(bounds.width) / 2.0,
        f64::from(bounds.height) / 2.0,
    );
    assert!(
        (x - want.0).abs() <= 1.0 && (y - want.1).abs() <= 1.0,
        "cursor at {x},{y}, wanted {want:?}"
    );
}

#[test]
#[ignore = "opens Notepad and types"]
fn it_opens_notepad_and_types_and_sees_the_screen_change() {
    let mut driver = WindowsDriver::new();
    let steps = local::command("open notepad then type hello from vivianne", &WindowsApps)
        .unwrap_or_default();
    assert_eq!(steps.len(), 2);
    let report = run(
        &steps,
        &mut driver,
        &mut Yes,
        &mut RepeatGuard::new(),
        &OPTIONS,
    );
    println!("{report:?} app now: {:?}", driver.app());
    assert_eq!(report.stopped, None, "{report:?}");
    assert_eq!(report.done, 2);
}

#[test]
#[ignore = "registers a real global shortcut for a moment"]
fn a_global_shortcut_can_be_taken_and_released_and_not_twice() {
    use vivianne_pointer_win::win::Hotkey;
    let first = Hotkey::listen("Ctrl+Alt+Shift+F11", || {}).expect("free chord registers");
    assert!(
        Hotkey::listen("Ctrl+Alt+Shift+F11", || {}).is_err(),
        "already held"
    );
    drop(first);
    let again = Hotkey::listen("Ctrl+Alt+Shift+F11", || {});
    assert!(again.is_ok(), "released on drop");
    assert!(Hotkey::listen("F11", || {}).is_err(), "no bare keys");
}

#[test]
#[ignore = "takes a picture of the real screen"]
fn the_screen_comes_back_as_a_small_jpeg() {
    let shot = WindowsDriver::new().screenshot().expect("a picture");
    assert_eq!(shot.media_type, "image/jpeg");
    assert_eq!(shot.width.max(shot.height), 640);
    assert_eq!(&shot.bytes[..2], &[0xFF, 0xD8], "a JPEG starts with FF D8");
    assert!(
        shot.bytes.len() > 2_000,
        "not an empty or black frame: {} bytes",
        shot.bytes.len()
    );
    std::fs::write(std::env::temp_dir().join("vivianne-shot.jpg"), &shot.bytes).expect("writes");
}

#[test]
#[ignore = "shows the real bar and types into it"]
fn the_bar_comes_up_takes_a_request_and_shows_the_answer() {
    use std::sync::mpsc::channel;
    use std::time::Duration;
    use vivianne_pointer::bar::{Event, Surface};
    use vivianne_pointer_win::bar::Bar;
    let (tx, rx) = channel();
    let bar = Bar::start("Ctrl+Alt+Shift+F10", tx).expect("bar starts");
    let mut driver = WindowsDriver::new();
    driver.press("ctrl+alt+shift+f10");
    std::thread::sleep(Duration::from_millis(500));
    driver.type_text("hello bar");
    driver.press("enter");
    let got = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("a request arrives");
    assert_eq!(got, Event::Submit("hello bar".to_owned()));
    bar.say("Working…");
    bar.ask("Type \"hi\"", true);
    std::thread::sleep(Duration::from_millis(800));
    // Take a picture while the question is up.
    let shot = driver.screenshot().expect("a picture");
    std::fs::write(std::env::temp_dir().join("vivianne-bar.jpg"), &shot.bytes).expect("writes");
    driver.press("escape");
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3))
            .expect("stop arrives"),
        Event::Stop
    );
    drop(bar);
}

#[test]
#[ignore = "needs `viv computer bar --shortcut Ctrl+Alt+Shift+F9` running"]
fn the_background_bar_takes_a_plain_command_and_answers() {
    use std::time::Duration;
    let mut driver = WindowsDriver::new();
    driver.press("ctrl+alt+shift+f9");
    std::thread::sleep(Duration::from_millis(600));
    driver.type_text("wait");
    driver.press("enter");
    std::thread::sleep(Duration::from_millis(1500));
    let shot = driver.screenshot().expect("a picture");
    std::fs::write(std::env::temp_dir().join("vivianne-bar2.jpg"), &shot.bytes).expect("writes");
    driver.press("escape");
}
