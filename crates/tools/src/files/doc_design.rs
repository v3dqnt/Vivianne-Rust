// Copied from Vivianne's original tools (agent/tools/files/doc_design.rs).
// Kept as close to the original as possible; do not restyle.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, clippy::expect_used, clippy::todo, clippy::dbg_macro, unsafe_code, missing_debug_implementations)]

//! The design layer shared by every document format: themes, the content
//! vocabulary (blocks with inline formatting), and an HTML/CSS renderer that
//! the system's own Chromium (Edge on every Windows machine, Chrome, Brave…)
//! prints to PDF.
//!
//! Why HTML for PDF: a browser engine does real typography (kerning, line
//! breaking, every script and emoji), tables, images and SVG charts, and its
//! print engine paginates with running page numbers. Placing glyphs by hand
//! (the `printpdf` path, kept as the fallback when no browser is installed)
//! can't come close. The same engine also screenshots a page, so the agent
//! can look at what it made, and renders charts to PNG for Word and
//! PowerPoint, which keep their native, editable formats.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

mod content;
pub use content::*;
mod html;
pub use html::*;
mod slides;
pub use slides::*;
mod charts;
pub use charts::*;
mod browser;
pub use browser::*;

// ── Themes ───────────────────────────────────────────────────────────────
//
// A theme is a design direction, not a colour swap: a type pairing, warm or
// cool neutrals, and one accent that is used sparingly (links, the lead
// series of a chart, an eyebrow label). Text stays near-black; structure
// comes from type, space and hairline rules rather than coloured blocks.

#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    /// Hex colours, no `#`.
    pub accent: String,
    pub accent2: String,
    /// Body text.
    pub ink: String,
    /// Secondary text: captions, labels.
    pub muted: String,
    /// Tertiary: running heads, the quietest labels.
    pub faint: String,
    /// The page.
    pub paper: String,
    /// Quiet fills: code, callouts.
    pub surface: String,
    /// Hairlines.
    pub line: String,
    /// Office font names (Word, PowerPoint, Excel), which must be installed
    /// where the file is opened.
    pub heading_font: String,
    pub body_font: String,
    /// CSS font stacks for PDF, where the fonts are embedded.
    pub heading_css: String,
    pub body_css: String,
    pub dark: bool,
}

pub const SANS_CSS: &str = "'Inter', 'Segoe UI Variable Text', 'Segoe UI', system-ui, -apple-system, 'Helvetica Neue', Arial, sans-serif";
pub const SERIF_CSS: &str = "'Source Serif 4', 'Source Serif Pro', Georgia, 'Cambria', 'Times New Roman', serif";
pub const MONO_CSS: &str = "'Cascadia Mono', 'Cascadia Code', Consolas, 'SF Mono', Menlo, monospace";

pub const PRESETS: &[&str] = &["modern", "editorial", "classic", "minimal", "warm", "forest", "midnight"];

impl Theme {
    pub fn preset(name: &str) -> Theme {
        // Cool neutrals by default; warm ones for the serif directions.
        let cool = |accent: &str| Theme {
            name: name.to_string(),
            accent: accent.into(),
            accent2: "0E8A7E".into(),
            ink: "18181B".into(),
            muted: "6B6B74".into(),
            faint: "A1A1AA".into(),
            paper: "FFFFFF".into(),
            surface: "F5F5F6".into(),
            line: "E4E4E7".into(),
            heading_font: "Aptos".into(),
            body_font: "Aptos".into(),
            heading_css: SANS_CSS.into(),
            body_css: SANS_CSS.into(),
            dark: false,
        };
        let warm = |accent: &str| Theme {
            ink: "1C1917".into(),
            muted: "6F6A64".into(),
            faint: "A8A29E".into(),
            surface: "F6F4F1".into(),
            line: "E7E3DD".into(),
            ..cool(accent)
        };
        match name {
            "editorial" => Theme {
                heading_font: "Georgia".into(),
                body_font: "Georgia".into(),
                heading_css: SERIF_CSS.into(),
                body_css: SERIF_CSS.into(),
                accent2: "3F6E8C".into(),
                ..warm("A6402B")
            },
            "classic" => Theme {
                heading_font: "Georgia".into(),
                heading_css: SERIF_CSS.into(),
                ink: "1A1F2B".into(),
                muted: "667085".into(),
                faint: "98A2B3".into(),
                surface: "F4F6F8".into(),
                line: "E4E7EC".into(),
                accent2: "9C7A3C".into(),
                ..cool("1F3A5F")
            },
            "minimal" => Theme { accent2: "71717A".into(), ..cool("18181B") },
            "warm" => Theme { heading_font: "Georgia".into(), heading_css: SERIF_CSS.into(), accent2: "4D7C6B".into(), ..warm("B4532A") },
            "forest" => Theme {
                ink: "17201B".into(),
                muted: "66706A".into(),
                faint: "9CA59F".into(),
                surface: "F3F6F4".into(),
                line: "E0E6E2".into(),
                accent2: "B08D3C".into(),
                ..cool("2F6B4F")
            },
            "midnight" => Theme {
                ink: "F4F4F5".into(),
                muted: "A1A1AA".into(),
                faint: "71717A".into(),
                paper: "0E1116".into(),
                surface: "171B22".into(),
                line: "2A2F38".into(),
                accent2: "5EC7B7".into(),
                dark: true,
                ..cool("8EA2FF")
            },
            _ => Theme { name: "modern".into(), ..cool("3451D1") },
        }
    }

    /// `theme` is a preset name, or `{preset?, accent?, accent2?,
    /// heading_font?, body_font?, dark?}` (a brand colour, say).
    pub fn from_arg(v: Option<&Value>) -> Theme {
        match v {
            Some(Value::String(s)) => Theme::preset(&s.to_lowercase()),
            Some(Value::Object(o)) => {
                let base = o.get("preset").and_then(|p| p.as_str()).unwrap_or(if o.get("dark").and_then(|d| d.as_bool()) == Some(true) { "midnight" } else { "modern" });
                let mut t = Theme::preset(&base.to_lowercase());
                if let Some(c) = o.get("accent").and_then(|c| c.as_str()).and_then(hex) {
                    t.accent = c;
                }
                if let Some(c) = o.get("accent2").and_then(|c| c.as_str()).and_then(hex) {
                    t.accent2 = c;
                }
                if let Some(f) = o.get("heading_font").and_then(|f| f.as_str()).filter(|f| !f.trim().is_empty()) {
                    t.heading_font = f.to_string();
                    t.heading_css = format!("'{}', {}", f.replace(['\'', '"'], ""), t.heading_css);
                }
                if let Some(f) = o.get("body_font").and_then(|f| f.as_str()).filter(|f| !f.trim().is_empty()) {
                    t.body_font = f.to_string();
                    t.body_css = format!("'{}', {}", f.replace(['\'', '"'], ""), t.body_css);
                }
                t
            }
            _ => Theme::preset("modern"),
        }
    }

    /// Chart series colours: the accent leads; comparisons are neutral, so
    /// the eye goes where the story is.
    pub fn palette(&self) -> Vec<String> {
        vec![
            self.accent.clone(),
            mix(&self.ink, &self.paper, 0.62),
            mix(&self.accent, &self.paper, 0.5),
            mix(&self.ink, &self.paper, 0.3),
            self.accent2.clone(),
            mix(&self.ink, &self.paper, 0.8),
            mix(&self.accent2, &self.paper, 0.45),
        ]
    }

    /// The accent mixed toward the page: `amount` 0 = accent, 1 = paper.
    pub fn tint(&self, amount: f32) -> String {
        mix(&self.accent, &self.paper, amount)
    }

    pub fn serif_headings(&self) -> bool {
        self.heading_css.starts_with(SERIF_CSS.split(',').next().unwrap_or("'Source Serif 4'")) || self.heading_css.contains("Source Serif")
    }
}

/// The bundled typefaces (SIL Open Font License; see `fonts/`), embedded in
/// every PDF so it looks the same on any machine.
fn font_face_css() -> &'static str {
    static CSS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    CSS.get_or_init(|| {
        use base64::Engine;
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        let face = |family: &str, style: &str, bytes: &[u8]| {
            format!("@font-face{{font-family:'{family}';font-style:{style};font-weight:100 900;font-display:block;src:url(data:font/woff2;base64,{}) format('woff2');}}", b64(bytes))
        };
        [
            face("Inter", "normal", include_bytes!("../../fonts/inter.woff2")),
            face("Inter", "italic", include_bytes!("../../fonts/inter-italic.woff2")),
            face("Source Serif 4", "normal", include_bytes!("../../fonts/source-serif-4.woff2")),
            face("Source Serif 4", "italic", include_bytes!("../../fonts/source-serif-4-italic.woff2")),
        ]
        .concat()
    })
}

/// `#4f46e5`, `4F46E5` or `#abc` → `4F46E5`.
pub fn hex(s: &str) -> Option<String> {
    let t = s.trim().trim_start_matches('#');
    let full = match t.len() {
        3 => t.chars().flat_map(|c| [c, c]).collect::<String>(),
        6 => t.to_string(),
        _ => return None,
    };
    full.chars().all(|c| c.is_ascii_hexdigit()).then(|| full.to_uppercase())
}

pub fn mix(a: &str, b: &str, amount: f32) -> String {
    let p = |s: &str, i: usize| u8::from_str_radix(s.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0) as f32;
    (0..3)
        .map(|k| {
            let v = p(a, k * 2) * (1.0 - amount) + p(b, k * 2) * amount;
            format!("{:02X}", v.round().clamp(0.0, 255.0) as u8)
        })
        .collect()
}

// ── Inline formatting ────────────────────────────────────────────────────

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

/// `**bold**`, `*italic*` / `_italic_`, `` `code` `` and `[text](url)`.
/// Anything unmatched stays literal, so a stray asterisk is just text.
pub fn spans(s: &str) -> Vec<Span> {
    fn inner(s: &str, bold: bool, italic: bool, out: &mut Vec<Span>) {
        let chars: Vec<char> = s.chars().collect();
        let mut buf = String::new();
        let mut i = 0;
        let flush = |buf: &mut String, out: &mut Vec<Span>| {
            if !buf.is_empty() {
                out.push(Span { text: std::mem::take(buf), bold, italic, ..Default::default() });
            }
        };
        let find = |from: usize, pat: &[char]| -> Option<usize> {
            (from..chars.len().saturating_sub(pat.len() - 1)).find(|&j| chars[j..j + pat.len()] == *pat)
        };
        while i < chars.len() {
            let c = chars[i];
            if c == '`' {
                if let Some(end) = find(i + 1, &['`']) {
                    flush(&mut buf, out);
                    out.push(Span { text: chars[i + 1..end].iter().collect(), bold, italic, code: true, link: None });
                    i = end + 1;
                    continue;
                }
            }
            if c == '*' && chars.get(i + 1) == Some(&'*') {
                if let Some(end) = find(i + 2, &['*', '*']).filter(|&e| e > i + 2) {
                    flush(&mut buf, out);
                    inner(&chars[i + 2..end].iter().collect::<String>(), true, italic, out);
                    i = end + 2;
                    continue;
                }
            }
            if (c == '*' || c == '_') && chars.get(i + 1).is_some_and(|n| !n.is_whitespace()) {
                // `_` only at a word start, so snake_case stays literal.
                let word_start = i == 0 || !chars[i - 1].is_alphanumeric();
                if c == '*' || word_start {
                    if let Some(end) = find(i + 1, &[c]).filter(|&e| e > i + 1 && !chars[e - 1].is_whitespace()) {
                        flush(&mut buf, out);
                        inner(&chars[i + 1..end].iter().collect::<String>(), bold, true, out);
                        i = end + 1;
                        continue;
                    }
                }
            }
            if c == '[' {
                if let Some(close) = find(i + 1, &[']']) {
                    if chars.get(close + 1) == Some(&'(') {
                        if let Some(end) = find(close + 2, &[')']) {
                            flush(&mut buf, out);
                            out.push(Span {
                                text: chars[i + 1..close].iter().collect(),
                                bold,
                                italic,
                                code: false,
                                link: Some(chars[close + 2..end].iter().collect()),
                            });
                            i = end + 1;
                            continue;
                        }
                    }
                }
            }
            buf.push(c);
            i += 1;
        }
        flush(&mut buf, out);
    }
    let mut out = Vec::new();
    inner(s, false, false, &mut out);
    out
}

pub fn plain(s: &str) -> String {
    spans(s).into_iter().map(|s| s.text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_markup() {
        let s = spans("Plain **bold** and *it* with `x_y` and [a link](https://e.x) and snake_case_name");
        assert!(s.iter().any(|x| x.text == "bold" && x.bold));
        assert!(s.iter().any(|x| x.text == "it" && x.italic));
        assert!(s.iter().any(|x| x.text == "x_y" && x.code));
        assert!(s.iter().any(|x| x.text == "a link" && x.link.as_deref() == Some("https://e.x")));
        assert_eq!(plain("snake_case_name stays"), "snake_case_name stays");
        assert_eq!(plain("2 * 3 = 6"), "2 * 3 = 6");
    }

    #[test]
    fn themes_and_colours() {
        assert_eq!(hex("#abc").as_deref(), Some("AABBCC"));
        assert_eq!(hex("4f46e5").as_deref(), Some("4F46E5"));
        assert_eq!(hex("nope"), None);
        assert_eq!(mix("000000", "FFFFFF", 0.5), "808080");
        let t = Theme::from_arg(Some(&serde_json::json!({ "preset": "classic", "accent": "#123456" })));
        assert_eq!(t.accent, "123456");
        assert!(t.heading_css.contains("Source Serif") && t.serif_headings());
    }

    #[test]
    fn numbers_read_well() {
        assert_eq!(cell_text(&serde_json::json!(1234567)), "1,234,567");
        assert_eq!(cell_text(&serde_json::json!(-1234.5)), "-1,234.5");
        assert!(looks_numeric("$1,200") && looks_numeric("12%") && !looks_numeric("Q1"));
        assert_eq!(nice_step(97.0), 20.0);
    }

    #[test]
    fn lists_nest_and_html_balances() {
        let blocks = parse_blocks(
            Some(&serde_json::json!([{ "type": "bullets", "items": ["a", { "text": "b", "items": ["b1", "b2"] }, "c"] }])),
            Path::new("."),
        )
        .unwrap();
        let html = blocks_html(&blocks, &Theme::preset("modern"));
        assert_eq!(html.matches("<ul>").count(), html.matches("</ul>").count());
        assert_eq!(html.matches("<li>").count(), html.matches("</li>").count());
        assert!(html.contains("b1"));
    }

    #[test]
    fn charts_render_every_kind() {
        for kind in ["bar", "hbar", "line", "area", "pie", "donut"] {
            let c = parse_chart(&serde_json::json!({ "kind": kind, "labels": ["Q1", "Q2", "Q3"], "series": [{ "name": "Revenue", "values": [10, 25.5, 18] }] })).unwrap();
            let svg = chart_svg(&c, &Theme::preset("modern"), 600, 300);
            assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"), "{kind}");
            assert!(!svg.contains("NaN"), "{kind}");
        }
        assert!(parse_chart(&serde_json::json!({ "kind": "radar", "labels": ["a"], "values": [1] })).is_err());
    }

    #[test]
    fn slides_pick_a_layout() {
        let s = parse_slides(
            &serde_json::json!([
                { "title": "Deck", "subtitle": "Q3" },
                { "title": "Points", "bullets": ["a"] },
                { "title": "By the numbers", "stats": [{ "value": "42%", "label": "growth" }] },
                { "quote": "Ship it", "by": "Someone" }
            ]),
            Path::new("."),
        )
        .unwrap();
        let layouts: Vec<&str> = s.iter().map(|x| x.layout.as_str()).collect();
        assert_eq!(layouts, ["title", "bullets", "stats", "quote"]);
        let html = deck_html(&s, &Theme::preset("modern"));
        assert_eq!(html.matches("class=\"slide").count(), 4);
    }

    #[test]
    fn words_under_any_key_reach_the_document() {
        // The shape a model actually sent: `content` instead of `text`,
        // `heading_level`, and a `bullet` block with its items in the text.
        let blocks = parse_blocks(
            Some(&serde_json::json!([
                { "type": "heading", "content": "Goa", "heading_level": 2 },
                { "content": "Five days in South Goa." },
                { "type": "bullet", "content": "\u{2022} Flights\n\u{2022} Hotel" },
                { "type": "divider", "content": null }
            ])),
            Path::new("."),
        )
        .unwrap();
        match &blocks[0] {
            Block::Heading { text, level } => assert_eq!((text.as_str(), *level), ("Goa", 2)),
            _ => panic!("heading"),
        }
        match &blocks[1] {
            Block::Paragraph { text } => assert_eq!(text, "Five days in South Goa."),
            _ => panic!("paragraph"),
        }
        match &blocks[2] {
            Block::List { items, .. } => assert_eq!(items.iter().map(|i| i.0.as_str()).collect::<Vec<_>>(), ["Flights", "Hotel"]),
            _ => panic!("list"),
        }
    }

    #[test]
    fn a_document_with_no_words_is_refused() {
        let err = parse_blocks(Some(&serde_json::json!([{ "type": "heading", "words": "x" }, { "type": "paragraph" }, { "type": "paragraph" }])), Path::new(".")).unwrap_err();
        assert!(err.contains("no words"), "{err}");
    }
}
