//! Part of `doc_design.rs`.

use super::*;

// ── Content ──────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct Series {
    pub name: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct Chart {
    /// bar (vertical), hbar, line, area, pie, donut.
    pub kind: String,
    pub title: String,
    pub labels: Vec<String>,
    pub series: Vec<Series>,
    pub unit: String,
}

#[derive(Debug, Clone)]
pub struct Metric {
    pub value: String,
    pub label: String,
    pub note: String,
}

#[derive(Debug, Clone)]
pub struct Image {
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub enum Block {
    Heading { text: String, level: u8 },
    Paragraph { text: String },
    /// `(text, nesting level)`.
    List { items: Vec<(String, u8)>, ordered: bool },
    Table { rows: Vec<Vec<String>>, header: bool, caption: String, align: Vec<String> },
    Image { image: Image, caption: String, width_pct: u32 },
    Quote { text: String, by: String },
    Callout { tone: String, title: String, text: String },
    Code { text: String, language: String },
    Metrics { items: Vec<Metric> },
    Chart { chart: Chart },
    Divider,
    PageBreak,
}

pub fn cell_text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) => {
            // 1234.5 → "1,234.5"; integers keep no decimals.
            n.as_f64().map(group_thousands).unwrap_or_else(|| n.to_string())
        }
        other => other.to_string(),
    }
}

pub(super) fn group_thousands(f: f64) -> String {
    if !f.is_finite() || f.abs() >= 1e15 {
        return f.to_string();
    }
    let s = if f.fract() == 0.0 { format!("{}", f as i64) } else { format!("{f}") };
    let (int, frac) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s.clone(), String::new()));
    let (sign, digits) = int.strip_prefix('-').map(|d| ("-", d.to_string())).unwrap_or(("", int.clone()));
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{sign}{out}{frac}")
}

pub(super) fn str_of<'a>(b: &'a Value, k: &str) -> &'a str {
    b.get(k).and_then(|v| v.as_str()).unwrap_or("")
}

/// A block's words. Models name the field several ways (`text`, `content`,
/// `body`, ...); every one means the same thing, and dropping the words because
/// of the key is how a document came out blank.
pub(super) fn text_of(b: &Value) -> String {
    for k in ["text", "content", "body", "value", "markdown"] {
        match b.get(k) {
            Some(Value::String(s)) if !s.trim().is_empty() => return s.clone(),
            Some(Value::Array(a)) if !a.is_empty() => {
                let parts: Vec<String> = a.iter().map(|v| v.as_str().map(String::from).unwrap_or_else(|| text_of(v))).filter(|s| !s.is_empty()).collect();
                if !parts.is_empty() {
                    return parts.join("\n");
                }
            }
            _ => {}
        }
    }
    String::new()
}

/// List items from `items` (or a synonym), failing that from the lines of the
/// block's text, with bullet and number markers removed.
pub(super) fn items_of(b: &Value, out: &mut Vec<(String, u8)>) {
    for k in ["items", "bullets", "points", "list"] {
        if b.get(k).and_then(|v| v.as_array()).is_some_and(|a| !a.is_empty()) {
            list_items(b.get(k), 0, out);
            return;
        }
    }
    for line in text_of(b).lines() {
        let t = line.trim().trim_start_matches(['\u{2022}', '-', '*', '\u{2013}', '\u{00b7}']).trim_start();
        let t = t.trim_start_matches(|c: char| c.is_ascii_digit()).trim_start_matches(['.', ')']).trim_start();
        if !t.is_empty() {
            out.push((t.to_string(), 0));
        }
    }
}

pub(super) fn list_items(v: Option<&Value>, level: u8, out: &mut Vec<(String, u8)>) {
    for item in v.and_then(|v| v.as_array()).into_iter().flatten() {
        match item {
            Value::String(s) => out.push((s.clone(), level)),
            Value::Object(_) => {
                out.push((text_of(item), level));
                list_items(item.get("items").or(item.get("children")), (level + 1).min(2), out);
            }
            other => out.push((cell_text(other), level)),
        }
    }
}

pub fn load_image(cwd: &Path, rel: &str) -> Result<Image, String> {
    let p = Path::new(rel);
    let path = if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) };
    let bytes = std::fs::read(&path).map_err(|e| format!("couldn't read image {}: {e}", path.display()))?;
    let mime = match path.extension().and_then(|e| e.to_str()).map(|e| e.to_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => return Err(format!("{}: images must be png, jpg, gif or webp", path.display())),
    };
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(&bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .ok_or_else(|| format!("couldn't read the size of {}", path.display()))?;
    Ok(Image { path, bytes, mime, width, height })
}

pub fn parse_chart(b: &Value) -> Result<Chart, String> {
    let labels: Vec<String> = b.get("labels").and_then(|l| l.as_array()).map(|a| a.iter().map(cell_text).collect()).unwrap_or_default();
    let mut series: Vec<Series> = b
        .get("series")
        .and_then(|s| s.as_array())
        .map(|a| {
            a.iter()
                .map(|s| Series {
                    name: str_of(s, "name").to_string(),
                    values: s.get("values").and_then(|v| v.as_array()).map(|v| v.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect()).unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    // Shorthand: `values` for a single series.
    if series.is_empty() {
        if let Some(v) = b.get("values").and_then(|v| v.as_array()) {
            series.push(Series { name: String::new(), values: v.iter().map(|x| x.as_f64().unwrap_or(0.0)).collect() });
        }
    }
    if series.is_empty() || labels.is_empty() {
        return Err("a chart needs `labels` and `series` ([{name, values}]) or `values`".into());
    }
    let kind = match str_of(b, "kind").to_lowercase().as_str() {
        "" | "bar" | "column" => "bar",
        "hbar" | "horizontal" | "barh" => "hbar",
        "line" => "line",
        "area" => "area",
        "pie" => "pie",
        "donut" | "doughnut" => "donut",
        other => return Err(format!("unknown chart kind '{other}': use bar, hbar, line, area, pie or donut")),
    }
    .to_string();
    Ok(Chart { kind, title: str_of(b, "title").to_string(), labels, series, unit: str_of(b, "unit").to_string() })
}

pub fn parse_blocks(v: Option<&Value>, cwd: &Path) -> Result<Vec<Block>, String> {
    let arr = v.and_then(|b| b.as_array()).ok_or("`blocks` must be an array")?;
    let mut out = Vec::new();
    for (i, b) in arr.iter().enumerate() {
        // Common names for the same block, normalised.
        let raw = str_of(b, "type").trim().to_lowercase();
        let (kind, implied_level): (&str, Option<u64>) = match raw.as_str() {
            "h1" | "title" => ("heading", Some(1)),
            "h2" | "subheading" | "subtitle" => ("heading", Some(2)),
            "h3" => ("heading", Some(3)),
            "p" | "para" | "body" => ("paragraph", None),
            "bullet" | "bulleted" | "bullet_list" | "bulleted_list" | "unordered_list" | "ul" => ("bullets", None),
            "ordered" | "ordered_list" | "numbered_list" | "ol" => ("numbered", None),
            "hr" | "separator" => ("divider", None),
            _ => (raw.as_str(), None),
        };
        let text = text_of(b);
        let at = |e: String| format!("block {i} ({kind}): {e}");
        out.push(match kind {
            "heading" => Block::Heading {
                text,
                level: implied_level
                    .or_else(|| ["level", "heading_level", "depth"].iter().find_map(|k| b.get(*k).and_then(|l| l.as_u64())))
                    .unwrap_or(1)
                    .clamp(1, 3) as u8,
            },
            "" | "paragraph" | "text" => Block::Paragraph { text },
            "bullets" | "list" | "numbered" => {
                let mut items = Vec::new();
                items_of(b, &mut items);
                Block::List { items, ordered: kind == "numbered" || b.get("ordered").and_then(|o| o.as_bool()).unwrap_or(false) }
            }
            "table" => Block::Table {
                rows: b
                    .get("rows")
                    .and_then(|r| r.as_array())
                    .map(|a| a.iter().map(|row| row.as_array().map(|c| c.iter().map(cell_text).collect()).unwrap_or_default()).collect())
                    .unwrap_or_default(),
                header: b.get("header").and_then(|h| h.as_bool()).unwrap_or(true),
                caption: str_of(b, "caption").to_string(),
                align: b.get("align").and_then(|a| a.as_array()).map(|a| a.iter().map(cell_text).collect()).unwrap_or_default(),
            },
            "image" => Block::Image {
                image: load_image(cwd, str_of(b, "path")).map_err(at)?,
                caption: str_of(b, "caption").to_string(),
                width_pct: b.get("width").and_then(|w| w.as_u64()).unwrap_or(100).clamp(10, 100) as u32,
            },
            "quote" => Block::Quote { text, by: str_of(b, "by").to_string() },
            "callout" | "note" => Block::Callout {
                tone: match str_of(b, "tone") {
                    t @ ("success" | "warning" | "danger") => t.to_string(),
                    _ => "info".to_string(),
                },
                title: str_of(b, "title").to_string(),
                text,
            },
            "code" => Block::Code { text, language: str_of(b, "language").to_string() },
            "metrics" | "stats" => Block::Metrics {
                items: b
                    .get("items")
                    .and_then(|a| a.as_array())
                    .map(|a| {
                        a.iter()
                            .map(|m| Metric { value: cell_text(m.get("value").unwrap_or(&Value::Null)), label: str_of(m, "label").into(), note: str_of(m, "note").into() })
                            .collect()
                    })
                    .unwrap_or_default(),
            },
            "chart" => Block::Chart { chart: parse_chart(b).map_err(at)? },
            "divider" | "rule" => Block::Divider,
            "page_break" | "pagebreak" => Block::PageBreak,
            other => {
                return Err(format!(
                    "block {i} has unknown type '{other}': use heading, paragraph, bullets, numbered, table, image, quote, callout, code, metrics, chart, divider or page_break"
                ))
            }
        });
    }
    // Words that went nowhere would make a blank document that only looks
    // finished: refuse it, and say where the words go.
    let textual = |b: &Block| matches!(b, Block::Heading { .. } | Block::Paragraph { .. } | Block::Quote { .. } | Block::Code { .. } | Block::Callout { .. } | Block::List { .. } | Block::Table { .. });
    let wordy = |b: &Block| match b {
        Block::Heading { text, .. } | Block::Paragraph { text } | Block::Quote { text, .. } | Block::Code { text, .. } => !text.trim().is_empty(),
        Block::Callout { text, title, .. } => !text.trim().is_empty() || !title.trim().is_empty(),
        Block::List { items, .. } => items.iter().any(|(t, _)| !t.trim().is_empty()),
        Block::Table { rows, .. } => rows.iter().flatten().any(|c| !c.trim().is_empty()),
        _ => true,
    };
    let total = out.iter().filter(|b| textual(b)).count();
    let empty = out.iter().filter(|b| textual(b) && !wordy(b)).count();
    if total > 0 && empty * 2 > total {
        return Err(format!(
            "{empty} of {total} text blocks have no words, so the document would come out mostly blank. Put each block's words in `text` (lists: `items`, an array of strings; tables: `rows`) and try again."
        ));
    }
    Ok(out)
}

/// Title, cover and page settings shared by PDF and Word.
#[derive(Debug, Clone, Default)]
pub struct DocMeta {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub date: String,
    pub cover: bool,
    pub letter: bool,
    pub landscape: bool,
    pub footer: String,
    /// A short label above the title ("Quarterly report", "Proposal").
    pub eyebrow: String,
    /// The page in millimetres, before orientation: A4 unless set.
    pub page: Option<(f32, f32)>,
}

impl DocMeta {
    pub fn from_args(args: &Value) -> DocMeta {
        DocMeta {
            title: str_of(args, "title").into(),
            subtitle: str_of(args, "subtitle").into(),
            author: str_of(args, "author").into(),
            date: str_of(args, "date").into(),
            cover: args.get("cover").and_then(|c| c.as_bool()).unwrap_or(false),
            letter: str_of(args, "page_size").eq_ignore_ascii_case("letter"),
            landscape: str_of(args, "orientation").eq_ignore_ascii_case("landscape"),
            footer: str_of(args, "footer").into(),
            eyebrow: str_of(args, "eyebrow").into(),
            page: args
                .get("page")
                .and_then(|p| Some((p.get("width_mm")?.as_f64()? as f32, p.get("height_mm")?.as_f64()? as f32)))
                .filter(|(w, h)| *w >= 20.0 && *h >= 20.0 && *w <= 2000.0 && *h <= 2000.0)
                .or_else(|| match str_of(args, "page_size").to_lowercase().as_str() {
                    "a3" => Some((297.0, 420.0)),
                    "a5" => Some((148.0, 210.0)),
                    "legal" => Some((215.9, 355.6)),
                    _ => None,
                }),
        }
    }
}
