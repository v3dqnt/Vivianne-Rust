//! Part of `doc_design.rs`.

use super::*;

// ── The system's browser ─────────────────────────────────────────────────

/// Edge, Chrome or another Chromium installed on this machine.
pub fn find_browser() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VIV_CHROMIUM") {
        let p = PathBuf::from(p);
        if p.exists() {
            return Some(p);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(windows)]
    {
        for base in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(|v| std::env::var(v).ok()) {
            for rel in [
                r"Microsoft\Edge\Application\msedge.exe",
                r"Google\Chrome\Application\chrome.exe",
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
                r"Chromium\Application\chrome.exe",
            ] {
                candidates.push(Path::new(&base).join(rel));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        for app in [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
            "/Applications/Chromium.app/Contents/MacOS/Chromium",
        ] {
            candidates.push(PathBuf::from(app));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for name in ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser", "microsoft-edge", "brave-browser"] {
            if let Some(path) = std::env::var_os("PATH") {
                for dir in std::env::split_paths(&path) {
                    candidates.push(dir.join(name));
                }
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Run the browser headless on an HTML string. `what` is the output flag
/// (`--print-to-pdf=…` or `--screenshot=…`), plus any extra flags.
pub(super) fn run_headless(html: &str, flags: &[String], out: &Path) -> Result<(), String> {
    let browser = find_browser().ok_or("no Chromium browser (Edge, Chrome, Brave) is installed")?;
    let work = std::env::temp_dir().join(format!("viv-doc-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let page = work.join("doc.html");
    std::fs::write(&page, html).map_err(|e| e.to_string())?;
    let url = url::Url::from_file_path(&page).map_err(|_| "bad temp path".to_string())?;
    let _ = std::fs::remove_file(out);

    let mut cmd = std::process::Command::new(&browser);
    cmd.args([
        "--headless=new",
        "--disable-gpu",
        "--no-first-run",
        "--no-default-browser-check",
        "--disable-extensions",
        "--hide-scrollbars",
        "--mute-audio",
        "--no-pdf-header-footer",
        "--run-all-compositor-stages-before-draw",
        "--virtual-time-budget=4000",
    ])
    .arg(format!("--user-data-dir={}", work.join("profile").display()))
    .args(flags)
    .arg(url.as_str())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().map_err(|e| format!("couldn't start {}: {e}", browser.display()))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(90);
    let result = loop {
        match child.try_wait() {
            Ok(Some(_)) => break Ok(()),
            Ok(None) if std::time::Instant::now() > deadline => {
                let _ = child.kill();
                break Err("the browser took too long to render the document".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => break Err(e.to_string()),
        }
    };
    // The browser may still hold its profile for a moment after exiting.
    for _ in 0..10 {
        if std::fs::remove_dir_all(&work).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    result?;
    match std::fs::metadata(out) {
        Ok(m) if m.len() > 0 => Ok(()),
        _ => Err("the browser didn't produce any output".into()),
    }
}

pub fn print_pdf(html: &str, out: &Path) -> Result<(), String> {
    run_headless(html, &[format!("--print-to-pdf={}", out.display())], out)
}

/// A PNG of the page's first `w`×`h` CSS pixels, at `scale`× resolution.
pub fn screenshot(html: &str, w: u32, h: u32, scale: f32, transparent: bool) -> Result<Vec<u8>, String> {
    let out = std::env::temp_dir().join(format!("viv-shot-{}.png", uuid::Uuid::new_v4()));
    let mut flags = vec![format!("--screenshot={}", out.display()), format!("--window-size={w},{h}"), format!("--force-device-scale-factor={scale}")];
    if transparent {
        flags.push("--default-background-color=00000000".into());
    }
    run_headless(html, &flags, &out)?;
    let bytes = std::fs::read(&out).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&out);
    bytes
}

/// A chart as a PNG (2× for print), for Word and PowerPoint.
pub fn chart_png(c: &Chart, theme: &Theme, w: u32, h: u32) -> Result<Vec<u8>, String> {
    let svg = chart_svg(c, theme, w, h);
    let bg = if theme.dark { "#111827" } else { "#ffffff" };
    let html = format!("<!doctype html><html><head><meta charset=\"utf-8\"><style>html,body{{margin:0;background:{bg}}}svg{{display:block;width:{w}px;height:{h}px}}</style></head><body>{svg}</body></html>");
    screenshot(&html, w, h, 2.0, false)
}
