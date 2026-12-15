// Copied from Vivianne's original tools (agent/tools/files/documents.rs).
// Kept as close to the original as possible; do not restyle.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::unwrap_used, clippy::expect_used, clippy::todo, clippy::dbg_macro, unsafe_code, missing_debug_implementations)]

//! Documents: `create_document` makes PDF, Word, Excel and PowerPoint files;
//! `inspect_document` and `edit_document` change one part of an existing one.
//!
//! ## Making
//!
//! One tool with a `format`, one content vocabulary (`doc_design::Block`) and
//! one set of themes for every format, so the model describes a document
//! once and it looks like the same document whatever it's saved as.
//!
//! Backends, and why:
//!   - **PDF** — HTML/CSS printed by the system's Chromium (`doc_design`):
//!     real typography, every script, tables, images, SVG charts, running
//!     page numbers. The model can also pass its own `html` for full control,
//!     or `slides` for a 16:9 PDF deck. Without a browser it falls back to
//!     `printpdf` (plain, Latin-only), and says so.
//!   - **DOCX** — `docx-rs`, with real styles (so Word's navigation pane and
//!     table of contents work), real list numbering, styled tables, images,
//!     and charts as images. Stays fully editable.
//!   - **XLSX** — `rust_xlsxwriter`: themed header, number formats, formulas,
//!     totals, frozen header, filters, and native Excel charts that stay live.
//!   - **PPTX** — OOXML written here (there is no credible PowerPoint crate):
//!     16:9, themed, with title, section, bullets, two-column, image, quote,
//!     stats, table and chart layouts. Text stays editable; charts are images.
//!
//! Every format can return a preview image of its first page or slide, so the
//! model can look at what it made and fix it before telling the user.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde_json::{json, Value};

use crate::files::doc_design::{self as dd, Block, Chart, DocMeta, Image, Slide, Theme};
use crate::builtin::{err, resolve_path, Tool, ToolResult};

mod pdf;
use pdf::*;
mod docx;
use docx::*;
mod xlsx;
use xlsx::*;
mod pptx;
use pptx::*;
mod edit;
pub use edit::*;

pub struct CreateDocumentTool {
    cwd: String,
}

impl CreateDocumentTool {
    pub fn new(cwd: String) -> Self {
        Self { cwd }
    }
}

// ── Tool ──────────────────────────────────────────────────────────────────

/// Pixels for a preview of the first page at screen resolution.
fn page_px(meta: &DocMeta) -> (u32, u32) {
    let (w, h) = dd::page_mm(meta);
    ((w * 96.0 / 25.4).round() as u32, (h * 96.0 / 25.4).round() as u32)
}

struct Outcome {
    /// Notes for the model (fallbacks taken, things to know).
    notes: Vec<String>,
    /// HTML of the first page/slide, for the preview image.
    preview: Option<(String, u32, u32)>,
}

fn render(format: &str, args: &Value, cwd: &Path, out: &Path) -> Result<Outcome, String> {
    let theme = Theme::from_arg(args.get("theme"));
    let meta = DocMeta::from_args(args);
    let mut notes = Vec::new();
    let mut preview = None;
    match format {
        "pdf" => {
            let html = if let Some(slides) = args.get("slides") {
                let slides = dd::parse_slides(slides, cwd)?;
                let html = dd::deck_html(&slides, &theme);
                preview = Some((html.clone(), 1280, 720));
                html
            } else if let Some(h) = args.get("html").and_then(|h| h.as_str()).filter(|h| !h.trim().is_empty()) {
                dd::custom_html(h, &meta, &theme)
            } else {
                dd::document_html(&meta, &dd::parse_blocks(args.get("blocks"), cwd)?, &theme)
            };
            if preview.is_none() {
                let (w, h) = page_px(&meta);
                preview = Some((html.clone(), w, h));
            }
            if let Err(e) = dd::print_pdf(&html, out) {
                // No browser: the plain renderer, which can't do slides or HTML.
                if args.get("slides").is_some() || args.get("html").is_some() {
                    return Err(format!("couldn't render the PDF: {e}"));
                }
                let blocks = dd::parse_blocks(args.get("blocks"), cwd)?;
                std::fs::write(out, build_pdf_plain(&meta.title, &blocks)?).map_err(|e| format!("couldn't write pdf: {e}"))?;
                notes.push(format!("Plain PDF: {e}, so it has no theme, images or charts, and only Latin text. Installing Edge or Chrome fixes this."));
                preview = None;
            }
        }
        "docx" => {
            let blocks = dd::parse_blocks(args.get("blocks"), cwd)?;
            build_docx(out, &meta, &blocks, &theme, &mut notes)?;
            let (w, h) = page_px(&meta);
            preview = Some((dd::document_html(&meta, &blocks, &theme), w, h));
        }
        "png" => {
            let html = args.get("html").and_then(|h| h.as_str()).filter(|h| !h.trim().is_empty()).ok_or("`html` is required for png: the design on its canvas")?;
            let size = args.get("size");
            let dim = |k: &str, d: u64| size.and_then(|s| s.get(k)).and_then(|v| v.as_u64()).unwrap_or(d).clamp(16, 4000) as u32;
            let (w, h) = (dim("width", 1080), dim("height", 1080));
            let page = dd::canvas_html(html, w, h);
            let png = dd::screenshot(&page, w, h, 2.0, false).map_err(|e| format!("couldn't render the image: {e}"))?;
            std::fs::write(out, &png).map_err(|e| format!("couldn't write png: {e}"))?;
            preview = Some((page, w, h));
        }
        "xlsx" => {
            let sheets = args.get("sheets").ok_or("`sheets` is required for xlsx")?;
            build_xlsx(out, sheets, &theme)?;
        }
        "pptx" => {
            let slides = dd::parse_slides(args.get("slides").ok_or("`slides` is required for pptx")?, cwd)?;
            build_pptx(out, &slides, &theme, &mut notes)?;
            preview = Some((dd::deck_html(&slides[..1], &theme), 1280, 720));
        }
        other => return Err(format!("unknown format '{other}': use pdf, docx, xlsx, pptx or png")),
    }
    Ok(Outcome { notes, preview })
}

#[async_trait]
impl Tool for CreateDocumentTool {
    fn name(&self) -> &str {
        "create_document"
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let Some(format) = args.get("format").and_then(|f| f.as_str()) else {
            return err("'format' is required: pdf, docx, xlsx, or pptx");
        };
        let Some(rel_path) = args.get("path").and_then(|p| p.as_str()).filter(|p| !p.trim().is_empty()) else {
            return err("'path' is required: where to write the document");
        };
        let base = std::path::PathBuf::from(&self.cwd);
        let path = {
            let p = Path::new(rel_path);
            if p.is_absolute() { p.to_path_buf() } else { base.join(p) }
        };
        if let Some(parent) = path.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                return err(format!("couldn't create {}: {e}", parent.display()));
            }
        }
        let want_preview = args.get("preview").and_then(|p| p.as_bool()).unwrap_or(true);
        let args = args.clone();
        let format = format.to_lowercase();
        let out = path.clone();

        // CPU-bound and blocking (zip, rendering, the browser process).
        let result = tokio::task::spawn_blocking(move || -> Result<(u64, Outcome, Option<Vec<u8>>), String> {
            let outcome = render(&format, &args, &base, &out)?;
            let bytes = std::fs::metadata(&out).map(|m| m.len()).map_err(|e| format!("couldn't stat written file: {e}"))?;
            let shot = match (&outcome.preview, want_preview) {
                (Some((html, w, h)), true) => dd::screenshot(html, *w, *h, 1.0, false).ok(),
                _ => None,
            };
            Ok((bytes, outcome, shot))
        })
        .await;

        let display = path.display().to_string();
        match result {
            Ok(Ok((bytes, outcome, shot))) => {
                let mut content = format!("Created {display} ({bytes} bytes).");
                for n in &outcome.notes {
                    content.push_str(&format!("\nNote: {n}"));
                }
                let mut details = serde_json::json!({
                    "kind": "document",
                    "path": display,
                    "format": path.extension().and_then(|e| e.to_str()).unwrap_or(""),
                    "bytes": bytes,
                });
                if let Some(png) = shot {
                    use base64::Engine;
                    content.push_str("\nAttached: a preview of the first page. Check it: fix anything that looks wrong (overflowing text, an empty or crowded slide, a broken table) before telling the user it's done.");
                    details["image_base64"] = Value::String(base64::engine::general_purpose::STANDARD.encode(png));
                    details["media_type"] = Value::String("image/png".into());
                }
                ToolResult { content, is_error: false, details: Some(details) }
            }
            Ok(Err(e)) => err(e),
            Err(e) => err(format!("document task panicked: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_covers_the_five_entities() {
        assert_eq!(xml_escape(r#"a&b<c>d"e'f"#), "a&amp;b&lt;c&gt;d&quot;e&apos;f");
    }

    #[test]
    fn cell_refs_and_columns() {
        assert_eq!(col_index("A"), Some(0));
        assert_eq!(col_index("AA"), Some(26));
        assert_eq!(cell_ref("F2"), Some((1, 5)));
        assert_eq!(col_letter(0), "A");
        assert_eq!(col_letter(27), "AB");
    }

    #[test]
    fn wrap_breaks_on_width_and_keeps_all_words() {
        let lines = wrap("one two three four five", 9);
        assert!(lines.iter().all(|l| l.len() <= 9), "over-long line: {lines:?}");
        assert_eq!(lines.join(" "), "one two three four five");
    }

    /// An unescaped `&` in a slide is the classic way to produce a .pptx
    /// PowerPoint refuses to open.
    #[test]
    fn slide_text_is_escaped() {
        let p = PPara::new("Q1 & <Q2>", 1800, "000000", "Segoe UI");
        let xml = p.xml("4F46E5", "A1A1AA");
        assert!(xml.contains("Q1 &amp; &lt;Q2&gt;") && !xml.contains("Q1 & <"));
    }

    /// Every format, from one description, into a temp folder: each file must
    /// be a valid package (every XML part parses) that reads back.
    #[test]
    fn writes_every_format() {
        let dir = std::env::temp_dir().join(format!("viv_doc_test_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let blocks = serde_json::json!([
            { "type": "heading", "text": "Overview" },
            { "type": "paragraph", "text": "Revenue grew **18%** with *strong* `Q3` results. See [the site](https://example.com) & more." },
            { "type": "bullets", "items": ["First & foremost", { "text": "Second", "items": ["Nested <point>"] }] },
            { "type": "numbered", "items": ["One", "Two"] },
            { "type": "table", "rows": [["Region", "Revenue"], ["EMEA", 1200], ["APAC", 950.5]] },
            { "type": "callout", "tone": "warning", "title": "Heads up", "text": "Costs rose." },
            { "type": "quote", "text": "Ship it.", "by": "Someone" },
            { "type": "code", "text": "fn main() {}" },
            { "type": "metrics", "items": [{ "value": "$4.2M", "label": "Revenue", "note": "+18%" }] },
            { "type": "divider" },
            { "type": "page_break" },
            { "type": "heading", "text": "Next", "level": 2 }
        ]);
        let base = serde_json::json!({ "title": "Q3 Report", "subtitle": "Board pack", "author": "Viv", "cover": true, "theme": "classic" });
        let mut notes = Vec::new();

        let meta = DocMeta::from_args(&base);
        let parsed = dd::parse_blocks(Some(&blocks), &dir).unwrap();
        build_docx(&dir.join("out.docx"), &meta, &parsed, &Theme::preset("classic"), &mut notes).unwrap();
        std::fs::write(dir.join("plain.pdf"), build_pdf_plain("Q3", &parsed).unwrap()).unwrap();
        build_xlsx(
            &dir.join("out.xlsx"),
            &serde_json::json!([{
                "name": "Sales", "columns": [{}, { "format": "currency" }, { "format": "percent" }],
                "rows": [["Region", "Revenue", "Share"], ["EMEA", 1200, 0.56], ["APAC", 950.5, "=B3/SUM(B2:B3)"]],
                "total_row": true,
                "charts": [{ "type": "column", "title": "Revenue", "categories": "A", "values": ["B"], "anchor": "E2" }]
            }]),
            &Theme::preset("modern"),
        )
        .unwrap();
        let slides = dd::parse_slides(
            &serde_json::json!([
                { "title": "Q3 & beyond", "subtitle": "Board" },
                { "title": "Agenda", "bullets": ["Results", { "text": "Plans", "items": ["Hiring"] }] },
                { "title": "Split", "left": { "heading": "Now", "bullets": ["a"] }, "right": { "heading": "Next", "bullets": ["b"] } },
                { "title": "Numbers", "stats": [{ "value": "18%", "label": "Growth" }] },
                { "title": "Table", "table": [["A", "B"], ["1", "2"]] },
                { "quote": "Ship it.", "by": "Someone" },
                { "title": "Section", "subtitle": "Part two", "layout": "section" }
            ]),
            &dir,
        )
        .unwrap();
        build_pptx(&dir.join("out.pptx"), &slides, &Theme::preset("midnight"), &mut notes).unwrap();

        for name in ["out.docx", "out.xlsx", "out.pptx"] {
            let f = std::fs::File::open(dir.join(name)).unwrap();
            let mut z = zip::ZipArchive::new(f).unwrap();
            for i in 0..z.len() {
                let mut part = z.by_index(i).unwrap();
                let pname = part.name().to_string();
                if pname.ends_with(".xml") || pname.ends_with(".rels") {
                    let mut s = String::new();
                    std::io::Read::read_to_string(&mut part, &mut s).unwrap();
                    let mut reader = quick_xml::Reader::from_str(&s);
                    loop {
                        match reader.read_event() {
                            Ok(quick_xml::events::Event::Eof) => break,
                            Ok(_) => {}
                            Err(e) => panic!("{name}:{pname} isn't well-formed XML: {e}"),
                        }
                    }
                }
            }
        }
        let pptx = std::fs::read(dir.join("out.pptx")).unwrap();
        assert!(!pptx.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod samples {
    use super::*;

    /// Writes one rich sample of every format, through the real pipeline
    /// (browser included), for looking at by eye.
    #[test]
    #[ignore = "run manually: cargo test --lib samples -- --ignored --nocapture"]
    fn write_samples() {
        let dir = std::path::PathBuf::from(std::env::var("VIV_SAMPLES").unwrap_or_else(|_| std::env::temp_dir().join("viv_samples").display().to_string()));
        std::fs::create_dir_all(&dir).unwrap();
        let icon = std::env::current_dir().unwrap().join("icons").join("128x128@2x.png").display().to_string();
        let chart = serde_json::json!({ "type": "chart", "kind": "bar", "title": "Revenue by quarter ($k)", "labels": ["Q1", "Q2", "Q3", "Q4"], "series": [{ "name": "2025", "values": [820, 940, 1105, 1230] }, { "name": "2026", "values": [960, 1120, 1310, 1480] }] });
        let blocks = serde_json::json!([
            { "type": "heading", "text": "Executive summary" },
            { "type": "paragraph", "text": "Revenue grew **18% year over year** to $4.2M, driven by *enterprise* expansion in EMEA. Gross margin held at 71% despite higher hosting costs; see [the dashboard](https://example.com) for detail." },
            { "type": "metrics", "items": [{ "value": "$4.2M", "label": "Revenue", "note": "+18% YoY" }, { "value": "71%", "label": "Gross margin", "note": "flat" }, { "value": "312", "label": "Customers", "note": "+41 net new" }] },
            { "type": "heading", "text": "Highlights", "level": 2 },
            { "type": "bullets", "items": ["Closed 3 enterprise deals over $250k", { "text": "Launched self-serve onboarding", "items": ["Time to value down from 9 days to 2", "Activation up 23%"] }, "Hired a VP of Sales"] },
            chart,
            { "type": "table", "caption": "Table 1: Revenue by region", "rows": [["Region", "Q3", "Q4", "Change"], ["EMEA", 1240, 1480, "+19%"], ["North America", 1810, 1950, "+8%"], ["APAC", 630, 770, "+22%"]] },
            { "type": "callout", "tone": "warning", "title": "Risk", "text": "Two of the top ten accounts renew in Q1; both are in active conversations." },
            { "type": "quote", "text": "The new onboarding made the product click for our whole team.", "by": "Head of Ops, a customer" },
            { "type": "heading", "text": "Next quarter", "level": 2 },
            { "type": "numbered", "items": ["Expand the EMEA team", "Ship SSO and audit logs", "Raise prices for new customers by 10%"] },
            { "type": "image", "path": icon, "caption": "Figure 1: The product icon", "width": 30 },
            { "type": "code", "text": "SELECT region, SUM(revenue) FROM sales GROUP BY region;" }
        ]);
        let doc = |format: &str, theme: &str| serde_json::json!({ "format": format, "title": "Q4 Business Review", "subtitle": "Prepared for the board", "author": "Vivianne", "date": "October 2026", "eyebrow": "Board report", "cover": true, "theme": theme, "blocks": blocks });
        let slides = serde_json::json!([
            { "title": "Q4 Business Review", "subtitle": "Board meeting · October 2026" },
            { "title": "Agenda", "bullets": ["Results", "Customers", { "text": "Plans", "items": ["Hiring", "Product"] }, "Risks"] },
            { "title": "By the numbers", "stats": [{ "value": "$4.2M", "label": "Revenue", "note": "+18% YoY" }, { "value": "71%", "label": "Gross margin" }, { "value": "312", "label": "Customers", "note": "+41" }] },
            { "title": "Revenue by quarter", "chart": { "kind": "line", "labels": ["Q1", "Q2", "Q3", "Q4"], "series": [{ "name": "2025", "values": [820, 940, 1105, 1230] }, { "name": "2026", "values": [960, 1120, 1310, 1480] }] } },
            { "title": "Where we stand", "left": { "heading": "Going well", "bullets": ["Enterprise pipeline", "Activation"] }, "right": { "heading": "Watch", "bullets": ["Hosting costs", "Two big renewals"] } },
            { "title": "By region", "table": [["Region", "Q3", "Q4"], ["EMEA", "1,240", "1,480"], ["North America", "1,810", "1,950"], ["APAC", "630", "770"]] },
            { "title": "The product", "image": icon, "bullets": ["Self-serve onboarding", "SSO next quarter"] },
            { "quote": "The new onboarding made the product click for our whole team.", "by": "Head of Ops, a customer" },
            { "layout": "section", "title": "Next quarter", "subtitle": "Plans and asks" },
            { "layout": "closing", "title": "Thank you", "subtitle": "Questions?" }
        ]);
        let jobs = vec![
            ("report.pdf", doc("pdf", "modern")),
            ("report.docx", doc("docx", "classic")),
            ("report-editorial.pdf", doc("pdf", "editorial")),
            ("deck.pptx", serde_json::json!({ "format": "pptx", "theme": "modern", "slides": slides })),
            ("deck-dark.pdf", serde_json::json!({ "format": "pdf", "theme": "midnight", "slides": slides })),
            ("sales.xlsx", serde_json::json!({ "format": "xlsx", "theme": "forest", "sheets": [{
                "name": "Sales", "columns": [{}, { "format": "currency" }, { "format": "currency" }, { "format": "percent" }],
                "rows": [["Region", "Q3", "Q4", "Growth"], ["EMEA", 1240, 1480, "=C2/B2-1"], ["North America", 1810, 1950, "=C3/B3-1"], ["APAC", 630, 770, "=C4/B4-1"]],
                "total_row": { "label": "Total", "columns": { "B": "sum", "C": "sum" } },
                "charts": [{ "type": "column", "title": "Revenue by region", "categories": "A", "values": ["B", "C"], "anchor": "F2" }]
            }] })),
        ];
        for (name, args) in jobs {
            let out = dir.join(name);
            let o = render(args["format"].as_str().unwrap(), &args, &dir, &out).unwrap();
            if let Some((html, w, h)) = &o.preview {
                std::fs::write(dir.join(format!("{name}.preview.png")), dd::screenshot(html, *w, *h, 1.0, false).unwrap()).unwrap();
            }
            println!("{} {:?}", out.display(), o.notes);
        }
    }
}

#[cfg(test)]
mod bisect {
    use super::*;

    #[test]
    #[ignore = "manual: one docx per block type, for opening in Word"]
    fn docx_per_block() {
        let dir = std::path::PathBuf::from(std::env::var("VIV_SAMPLES").unwrap());
        let icon = std::env::current_dir().unwrap().join("icons").join("128x128@2x.png").display().to_string();
        let cases = serde_json::json!({
            "plain": [{ "type": "paragraph", "text": "Hello" }],
            "link": [{ "type": "paragraph", "text": "See [site](https://example.com)" }],
            "code_span": [{ "type": "paragraph", "text": "Use `x`" }],
            "bullets": [{ "type": "bullets", "items": ["a", { "text": "b", "items": ["c"] }] }],
            "numbered": [{ "type": "numbered", "items": ["a", "b"] }],
            "table": [{ "type": "table", "rows": [["A", "B"], ["1", "2"]] }],
            "image": [{ "type": "image", "path": icon }],
            "callout": [{ "type": "callout", "text": "x" }],
            "quote": [{ "type": "quote", "text": "x", "by": "y" }],
            "code": [{ "type": "code", "text": "a\nb" }],
            "metrics": [{ "type": "metrics", "items": [{ "value": "1", "label": "x" }] }],
            "divider": [{ "type": "divider" }],
            "heading": [{ "type": "heading", "text": "H" }]
        });
        for (name, blocks) in cases.as_object().unwrap() {
            let parsed = dd::parse_blocks(Some(blocks), &dir).unwrap();
            let meta = DocMeta { title: "T".into(), ..Default::default() };
            build_docx(&dir.join(format!("b_{name}.docx")), &meta, &parsed, &Theme::preset("modern"), &mut Vec::new()).unwrap();
        }
        let meta = DocMeta { title: "T".into(), cover: true, ..Default::default() };
        build_docx(&dir.join("b_cover.docx"), &meta, &[], &Theme::preset("modern"), &mut Vec::new()).unwrap();
        build_docx(&dir.join("b_empty.docx"), &DocMeta::default(), &[], &Theme::preset("modern"), &mut Vec::new()).unwrap();
    }
}

#[cfg(test)]
mod template_samples {
    use super::*;

    #[test]
    #[ignore = "manual: renders the guide's templates"]
    fn render_templates() {
        let dir = std::path::PathBuf::from(std::env::var("VIV_SAMPLES").unwrap());
        let t = |n: &str| std::fs::read_to_string(format!("../../vivianne-guides/design/templates/{n}.html")).unwrap();
        for (name, args) in [
            ("cv.pdf", serde_json::json!({ "format": "pdf", "html": t("cv") })),
            ("invoice.pdf", serde_json::json!({ "format": "pdf", "html": t("invoice") })),
            ("letter.pdf", serde_json::json!({ "format": "pdf", "html": t("letter") })),
            ("poster.png", serde_json::json!({ "format": "png", "html": t("poster"), "size": { "width": 1123, "height": 1587 } })),
            ("social.png", serde_json::json!({ "format": "png", "html": t("social"), "size": { "width": 1080, "height": 1350 } })),
        ] {
            render(args["format"].as_str().unwrap(), &args, &dir, &dir.join(name)).unwrap();
        }
    }
}

// ═══ Editing existing documents ═══
//
// Editing existing PDF / DOCX / XLSX / PPTX files, and describing their
// addressable parts so a specific piece can be targeted.
//
// `documents.rs` only ever *generated* files. The gap that leaves is not
// cosmetic: the only way to change one sentence of a report was to regenerate
// the whole document from a description, which loses every edit made by hand
// in Word since it was produced. This module changes files in place instead.
//
// ## The central design decision: edit the XML, do not regenerate
//
// DOCX, XLSX and PPTX are zip archives of XML parts. The tempting
// implementation is read-everything-into-a-model, mutate, write a fresh file
// with the generation crates already in `Cargo.toml`. That is far less code
// and it is quietly destructive: `rust_xlsxwriter` would emit a workbook with
// the requested cell changed and every style, formula, chart, merged range,
// pivot table and conditional format silently gone. A tool that damages the
// user's file while reporting success is worse than one that refuses.
//
// So each edit rewrites only the bytes of the one XML part it touches and
// copies every other entry of the zip through untouched. What this module
// cannot express, it declines to do.
//
// ## Part addressing
//
// Every format exposes stable part ids, which is what lets the UI show a list
// of parts and hand one back to the model:
//
// | format | id            | meaning                      |
// |--------|---------------|------------------------------|
// | docx   | `p:3`         | 4th paragraph (0-based)      |
// | xlsx   | `Sheet1!B4`   | one cell                     |
// | pptx   | `slide:2:1`   | 2nd text box on slide 2      |
// | pdf    | `page:5`      | one page                     |
//
// ## PDF is different, deliberately
//

#[cfg(test)]
mod edit_tests {
    use super::*;

    #[test]
    fn an_edit_of_a_document_leaves_no_temp_file_whether_it_works_or_not() {
        use std::io::Write as _;
        let dir = std::env::temp_dir().join(format!("viv-zip-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.docx");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let opts: zip::write::FileOptions<'_, ()> = zip::write::FileOptions::default();
        zip.start_file("word/document.xml", opts).unwrap();
        zip.write_all(b"<w:body/>").unwrap();
        zip.finish().unwrap();
        let names = || -> Vec<String> { std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect() };
        assert!(replace_zip_entry(&path, "word/missing.xml", "x").unwrap_err().contains("not present"));
        assert_eq!(names(), ["a.docx"], "a failed edit leaves nothing behind");
        replace_zip_entry(&path, "word/document.xml", "<w:body>new</w:body>").unwrap();
        assert_eq!(names(), ["a.docx"], "a good one too");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut text = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut text).unwrap();
        assert_eq!(text, "<w:body>new</w:body>");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collects_runs_of_one_paragraph_as_one_block() {
        // Word splits a sentence across runs at every formatting change; a
        // paragraph's text is the concatenation, not any single run.
        let xml = r#"<w:body><w:p><w:r><w:t>Hello </w:t></w:r><w:r><w:t>world</w:t></w:r></w:p>
                     <w:p><w:r><w:t>Second</w:t></w:r></w:p></w:body>"#;
        let blocks = collect_blocks(xml, "w:p", "w:t");
        assert_eq!(blocks, vec!["Hello world".to_string(), "Second".to_string()]);
    }

    #[test]
    fn replacement_collapses_into_the_first_run() {
        let xml = r#"<w:body><w:p><w:r><w:t>Hello </w:t></w:r><w:r><w:t>world</w:t></w:r></w:p></w:body>"#;
        let out = replace_block_text(xml, "w:p", "w:t", 0, "Replaced").expect("rewrite");
        assert_eq!(collect_blocks(&out, "w:p", "w:t"), vec!["Replaced".to_string()]);
        // The second run's element survives (formatting intact), just emptied.
        assert_eq!(out.matches("<w:t>").count(), 2);
    }

    #[test]
    fn only_the_targeted_block_changes() {
        let xml = r#"<w:body><w:p><w:r><w:t>one</w:t></w:r></w:p><w:p><w:r><w:t>two</w:t></w:r></w:p></w:body>"#;
        let out = replace_block_text(xml, "w:p", "w:t", 1, "TWO").expect("rewrite");
        assert_eq!(collect_blocks(&out, "w:p", "w:t"), vec!["one".to_string(), "TWO".to_string()]);
    }

    #[test]
    fn an_out_of_range_index_is_an_error_not_a_silent_no_op() {
        let xml = r#"<w:body><w:p><w:r><w:t>one</w:t></w:r></w:p></w:body>"#;
        assert!(replace_block_text(xml, "w:p", "w:t", 7, "x").is_err());
    }

    #[test]
    fn special_characters_are_escaped_exactly_once() {
        let xml = r#"<w:body><w:p><w:r><w:t>old</w:t></w:r></w:p></w:body>"#;
        let out = replace_block_text(xml, "w:p", "w:t", 0, "A & B <tag>").expect("rewrite");
        assert!(out.contains("&amp;"), "ampersand should be escaped: {out}");
        assert!(!out.contains("&amp;amp;"), "and not double-escaped: {out}");
        assert_eq!(collect_blocks(&out, "w:p", "w:t"), vec!["A & B <tag>".to_string()]);
    }
}
