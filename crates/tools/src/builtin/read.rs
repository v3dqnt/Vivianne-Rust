//! Part of `builtin.rs`.

use super::*;

// ── read ─────────────────────────────────────────────────────────────────────

pub struct ReadTool { cwd: String }
impl ReadTool { pub fn new(cwd: String) -> Self { Self { cwd } } }

pub(super) const MAX_READ_LINES: usize = 2000;
pub(super) const MAX_READ_BYTES: usize = 50_000;

#[async_trait]
impl Tool for ReadTool {
    fn name(&self) -> &str { "read" }
    /// Longer than the other file tools: OCR goes over the network, and PDF and Office text take time on a large file.
    fn timeout(&self) -> Option<Duration> {
        Some(READ_LIMIT)
    }

    async fn execute(&self, args: &serde_json::Value, _cwd: &str) -> ToolResult {
        let path = args["path"].as_str().unwrap_or("").to_string();
        let full = resolve_path(&self.cwd, &path);

        // Existence check.
        let Ok(meta) = tokio::fs::metadata(&full).await else {
            return ToolResult {
                content: format!("Error reading file: {} not found", path),
                is_error: true,
                details: None,
            };
        };
        if meta.is_dir() {
            return ToolResult {
                content: format!("{} is a directory. Use ls.", path),
                is_error: true,
                details: None,
            };
        }

        let ext = full.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();

        // ── Jupyter notebook ──
        if ext == "ipynb" {
            let text = match tokio::fs::read_to_string(&full).await {
                Ok(t) => t,
                Err(e) => return ToolResult { content: format!("Error reading notebook: {e}"), is_error: true, details: None },
            };
            let parsed: serde_json::Value = match serde_json::from_str(&text) {
                Ok(v) => v,
                Err(e) => return ToolResult { content: format!("Notebook is not valid JSON: {e}"), is_error: true, details: None },
            };
            return read_notebook_summary(&path, parsed);
        }

        // ── Image ──
        if is_image_ext(&ext) {
            let do_ocr = args.get("ocr").and_then(|v| v.as_bool()).unwrap_or(false);
            if do_ocr {
                return read_image(path.clone(), full.clone(), true).await;
            }
            return read_image(path.clone(), full.clone(), false).await;
        }

        // ── PDF ──
        if ext == "pdf" {
            let pages = args["pages"].as_str().unwrap_or("").to_string();
            return read_pdf_summary(&path, &full, &pages).await;
        }

        // ── Word, Excel, PowerPoint ──
        // Their text, part by part, rather than a hexdump of the zip: an agent
        // that wrote a document must be able to read it back to check it.
        if matches!(ext.as_str(), "docx" | "xlsx" | "pptx") {
            let p = full.clone();
            return match tokio::task::spawn_blocking(move || crate::files::documents::inspect(&p)).await {
                Ok(Ok(parts)) => {
                    let filled: Vec<_> = parts.iter().filter(|x| !x.text.trim().is_empty()).collect();
                    let body = filled.iter().map(|x| format!("[{}] {}", x.label, x.text)).collect::<Vec<_>>().join("\n");
                    let empty = parts.len() - filled.len();
                    ToolResult {
                        content: format!(
                            "{path}: {} parts, {} with text{}\n\n{}",
                            parts.len(),
                            filled.len(),
                            if empty > 0 { format!(", {empty} empty") } else { String::new() },
                            if body.is_empty() { "(no text in this document)".to_string() } else { body }
                        ),
                        is_error: false,
                        details: Some(json!({ "path": path, "parts": parts.len(), "withText": filled.len() })),
                    }
                }
                Ok(Err(e)) => ToolResult { content: format!("Couldn't read {path}: {e}"), is_error: true, details: None },
                Err(e) => ToolResult { content: format!("Couldn't read {path}: {e}"), is_error: true, details: None },
            };
        }

        // ── Text ──
        let offset = args["offset"].as_u64().unwrap_or(0) as usize;
        let limit = args["limit"].as_u64().unwrap_or(0) as usize;
        let start = offset.saturating_sub(1);
        // A file too big to hold is read as a window (the first screenful, or what `offset` and `limit` ask for); every
        // line is still counted, so the total is true.
        let big = meta.len() > BIG_FILE_BYTES;
        let keep = if big { MAX_READ_LINES } else { usize::MAX };
        let end = (limit > 0).then(|| start.saturating_add(limit));
        let scanned = {
            let full = full.clone();
            tokio::task::spawn_blocking(move || crate::read_text::scan(&full, start, end, keep)).await
        };
        let (lines, total) = match scanned {
            Ok(Ok(crate::read_text::Scan::Text { lines, total })) => (lines, total),
            Ok(Ok(crate::read_text::Scan::Binary)) => return binary_summary(&path, &full, meta.len()).await,
            Ok(Err(e)) => return ToolResult { content: format!("Error reading file: {e}"), is_error: true, details: None },
            Err(e) => return ToolResult { content: format!("Error reading file: {e}"), is_error: true, details: None },
        };
        let first = start.min(total);
        let mut numbered = String::with_capacity(lines.len() * 40);
        for (i, line) in lines.iter().enumerate() {
            numbered.push_str(&format!("{:>6}\t{}\n", first + i + 1, line));
        }
        let (mut result, truncated) = truncate_text(&numbered, MAX_READ_LINES, MAX_READ_BYTES);
        let shown_to = first + lines.len();
        let more = big && shown_to < total && end.is_none_or(|e| shown_to < e);
        // `truncate_text` already appends a notice when it cuts something, but the far more common case is a small
        // file shown in full, where there was previously no signal at all of the total line count: the model could not
        // tell "this really is the whole file" from "this got silently cut".
        if more {
            result.push_str(&format!("\n[{total} lines in all; showing {} to {shown_to}. Read on with offset {}.]", first + 1, shown_to + 1));
        } else if !truncated {
            result.push_str(&format!("\n[{total} lines total]"));
        }
        ToolResult {
            content: result,
            is_error: false,
            details: Some(json!({
                "path": path,
                "lines": total,
                "shown": lines.len(),
                "truncated": truncated || more,
            })),
        }
    }
}

/// Above this a text file is read as a window, not whole.
pub(super) const BIG_FILE_BYTES: u64 = 8 * 1024 * 1024;

/// Not text: its size and the start of it in hex, without reading the rest.
pub(super) async fn binary_summary(path: &str, full: &Path, size: u64) -> ToolResult {
    use tokio::io::AsyncReadExt;
    let mut head = vec![0u8; 128];
    let got = match tokio::fs::File::open(full).await {
        Ok(mut file) => file.read(&mut head).await.unwrap_or(0),
        Err(e) => return ToolResult { content: format!("Error reading file: {e}"), is_error: true, details: None },
    };
    let hex = head[..got].iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ");
    ToolResult {
        content: format!("Binary file: {path} ({size} bytes)\nHead (128 bytes hex):\n{hex}"),
        is_error: false,
        details: Some(json!({ "path": path, "binary": true, "size": size })),
    }
}

pub(crate) fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "ico")
}

/// Longest edge a decoded image is downscaled to before being sent to the
/// model — Anthropic's documented ideal max edge for vision input. Without
/// this a multi-megapixel screenshot goes over the wire at full resolution
/// for no accuracy benefit, just token/bandwidth cost.
pub(super) const MAX_IMAGE_EDGE: u32 = 1568;

pub(super) async fn read_image(display_path: String, full: PathBuf, do_ocr: bool) -> ToolResult {
    let (w, h, fmt, bytes, image_b64, media_type, encode_err) = {
        let full_path = full.clone();
        let result = tokio::task::spawn_blocking(move || -> Result<(u32, u32, String, u64, Option<String>, &'static str, Option<String>), String> {
            let raw = std::fs::read(&full_path).map_err(|e| e.to_string())?;
            let img = image::load_from_memory(&raw).map_err(|e| e.to_string())?;
            let (w, h) = (img.width(), img.height());
            let format = image::guess_format(&raw).ok();
            let fmt = match format {
                Some(f) => format!("{:?}", f).to_lowercase(),
                None => "unknown".to_string(),
            };

            // Already small enough, and already a format the model can take
            // as-is: pass the original bytes straight through rather than
            // decoding and re-encoding as PNG. For a photo, decode+RGBA8+PNG
            // can ship several MB of lossless base64 where the original JPEG
            // was a fraction of that — a token-cost regression for the sake
            // of a re-encode nothing needed.
            let already_fine = w.max(h) <= MAX_IMAGE_EDGE
                && matches!(format, Some(image::ImageFormat::Png) | Some(image::ImageFormat::Jpeg));
            if already_fine {
                use base64::Engine;
                let media_type = if format == Some(image::ImageFormat::Jpeg) { "image/jpeg" } else { "image/png" };
                let b64 = base64::engine::general_purpose::STANDARD.encode(&raw);
                return Ok((w, h, fmt, raw.len() as u64, Some(b64), media_type, None));
            }

            let longest = w.max(h);
            let scaled = if longest > MAX_IMAGE_EDGE {
                let scale = MAX_IMAGE_EDGE as f64 / longest as f64;
                img.resize((w as f64 * scale) as u32, (h as f64 * scale) as u32, image::imageops::FilterType::Triangle)
            } else {
                img
            };

            // RGB8 unless the source actually has transparency to preserve —
            // an opaque PNG or a resized JPEG doesn't need an all-255 alpha
            // channel inflating what the PNG encoder has to compress.
            let has_alpha = scaled.color().has_alpha();
            let mut png_bytes: Vec<u8> = Vec::with_capacity((scaled.width() * scaled.height()) as usize);
            let encode_err = {
                use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
                use image::ImageEncoder;
                let encoder = PngEncoder::new_with_quality(&mut png_bytes, CompressionType::Fast, PngFilterType::Adaptive);
                let encode_result = if has_alpha {
                    let rgba = scaled.to_rgba8();
                    encoder.write_image(rgba.as_raw(), rgba.width(), rgba.height(), image::ExtendedColorType::Rgba8)
                } else {
                    let rgb = scaled.to_rgb8();
                    encoder.write_image(rgb.as_raw(), rgb.width(), rgb.height(), image::ExtendedColorType::Rgb8)
                };
                encode_result.err().map(|e| e.to_string())
            };
            let image_b64 = if encode_err.is_none() {
                use base64::Engine;
                Some(base64::engine::general_purpose::STANDARD.encode(&png_bytes))
            } else {
                None
            };

            Ok((w, h, fmt, raw.len() as u64, image_b64, "image/png", encode_err))
        }).await;
        match result {
            Ok(Ok(v)) => v,
            Ok(Err(e)) => return ToolResult { content: format!("Error decoding image: {e}"), is_error: true, details: None },
            Err(e) => return ToolResult { content: format!("Internal error: {e}"), is_error: true, details: None },
        }
    };

    let mut content = format!(
        "Image: {}\n  format: {}\n  size: {}×{} px\n  bytes: {}",
        display_path, fmt, w, h, bytes
    );
    if let Some(e) = &encode_err {
        content.push_str(&format!("\n  (could not re-encode this image for viewing: {e} — only this text summary is available)"));
    }

    if do_ocr {
        // Reading text out of an image is not ported yet; the model can still see the image itself.
        content.push_str("\n  OCR not available: set HUGGINGFACE_TOKEN env var for API inference, or check internet connection.");
    }

    let mut details = json!({
        "path": display_path,
        "kind": "image",
        "format": fmt,
        "width": w,
        "height": h,
        "bytes": bytes,
    });
    // `image_base64`/`media_type` are the exact keys the tool dispatcher
    // already looks for (see `computer::execute_pointer_action`'s
    // screenshot action) to attach an Image content block — no dispatch-side
    // change needed to wire this up.
    // `media_type` matches whichever path produced `image_b64`: the original
    // file's real type when passed through unmodified, "image/png" whenever
    // this function did the encoding itself.
    if let Some(b64) = image_b64 {
        details["image_base64"] = json!(b64);
        details["media_type"] = json!(media_type);
    }

    ToolResult { content, is_error: false, details: Some(details) }
}

pub(super) async fn read_pdf_summary(display_path: &str, full: &PathBuf, pages: &str) -> ToolResult {
    let display = display_path.to_string();
    let full = full.clone();
    let pages = pages.to_string();
    let result = tokio::task::spawn_blocking(move || -> Result<(usize, String, u64), String> {
        let bytes = std::fs::read(&full).map_err(|e| e.to_string())?;
        if !bytes.starts_with(b"%PDF-") {
            return Err("not a PDF (missing %PDF- header)".to_string());
        }
        let size = bytes.len() as u64;
        // Cheap page count: `/Type /Page` object occurrences (not /Pages).
        // Regex on the raw bytes; this misses encrypted PDFs but doesn't crash.
        let text = String::from_utf8_lossy(&bytes).to_string();
        let re = regex::Regex::new(r"/Type\s*/Page[^s]").unwrap();
        let page_count = re.find_iter(&text).count();
        // Best-effort text: extract every parenthesized string inside a `BT ... ET`
        // block. This is a real PDF text extractor's toy version — hits the
        // common case of "text in a form-XObject" without decoding CMAP fonts.
        let mut extracted = String::new();
        let bt = regex::Regex::new(r"(?s)BT\b(.*?)\bET").unwrap();
        let tj = regex::Regex::new(r"\((?:\\.|[^\\)])*\)").unwrap();
        for cap in bt.captures_iter(&text) {
            let block = &cap[1];
            for m in tj.find_iter(block) {
                let s = &m.as_str()[1..m.as_str().len() - 1];
                extracted.push_str(&s.replace("\\(", "(").replace("\\)", ")"));
                extracted.push(' ');
            }
            extracted.push('\n');
        }
        let extracted = extracted.trim().to_string();

        // Page filter: keep the requested slice of extracted output when `pages`
        // is set. Since our extractor isn't page-aware, we approximate by
        // splitting on double-newline as a page separator.
        let extracted = if pages.is_empty() {
            extracted
        } else {
            let ranges = parse_page_range(&pages, page_count);
            let all_pages: Vec<&str> = extracted.split("\n\n").collect();
            let mut buf = String::new();
            for (i, p) in all_pages.iter().enumerate() {
                if ranges.contains(&(i + 1)) {
                    buf.push_str(p);
                    buf.push_str("\n\n");
                }
            }
            buf.trim().to_string()
        };
        Ok((page_count, extracted, size))
    }).await;
    match result {
        Ok(Ok((pages_n, text, size))) => {
            let (clipped, truncated) = truncate_text(&text, MAX_READ_LINES, MAX_READ_BYTES);
            let body = if clipped.trim().is_empty() {
                "(no text extracted — PDF may be image-only, encrypted, or use custom fonts)".to_string()
            } else { clipped };
            ToolResult {
                content: format!(
                    "PDF: {}\n  pages: {pages_n}\n  bytes: {size}\n  extracted text:\n\n{body}",
                    display
                ),
                is_error: false,
                details: Some(json!({
                    "path": display,
                    "kind": "pdf",
                    "pages": pages_n,
                    "bytes": size,
                    "truncated": truncated,
                })),
            }
        }
        Ok(Err(e)) => ToolResult { content: format!("Error reading PDF: {e}"), is_error: true, details: None },
        Err(e) => ToolResult { content: format!("Internal error: {e}"), is_error: true, details: None },
    }
}

pub(super) fn parse_page_range(spec: &str, total: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if let Some((a, b)) = part.split_once('-') {
            let a: usize = a.trim().parse().unwrap_or(1);
            let b: usize = b.trim().parse().unwrap_or(total);
            for i in a..=b.min(total) { out.push(i); }
        } else if let Ok(n) = part.parse::<usize>() {
            out.push(n);
        }
    }
    out
}

pub(super) fn read_notebook_summary(display_path: &str, nb: serde_json::Value) -> ToolResult {
    let cells = nb.get("cells").and_then(|c| c.as_array()).cloned().unwrap_or_default();
    let mut out = format!("Jupyter notebook: {}\n  cells: {}\n", display_path, cells.len());
    let mut ncode = 0usize;
    let mut nmd = 0usize;
    for (i, cell) in cells.iter().enumerate() {
        let cell_type = cell.get("cell_type").and_then(|v| v.as_str()).unwrap_or("");
        if cell_type == "code" { ncode += 1; } else if cell_type == "markdown" { nmd += 1; }
        let src = cell.get("source");
        let text = match src {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(serde_json::Value::Array(arr)) => arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join(""),
            _ => String::new(),
        };
        let head_line = text.lines().next().unwrap_or("").trim();
        let short = if head_line.chars().count() > 100 {
            format!("{}...", head_line.chars().take(100).collect::<String>())
        } else {
            head_line.to_string()
        };
        out.push_str(&format!("[{i}] {cell_type}: {short}\n"));
    }
    out.push_str(&format!("\n  code cells: {ncode}, markdown cells: {nmd}\n"));
    ToolResult {
        content: out,
        is_error: false,
        details: Some(json!({
            "path": display_path,
            "kind": "notebook",
            "cells": cells.len(),
            "code_cells": ncode,
            "markdown_cells": nmd,
        })),
    }
}
