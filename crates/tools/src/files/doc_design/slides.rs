//! Part of `doc_design.rs`.

use super::*;

// ── Slides as HTML (PDF decks, and slide previews) ───────────────────────

#[derive(Debug, Clone)]
pub struct Slide {
    pub layout: String,
    pub title: String,
    pub subtitle: String,
    pub bullets: Vec<(String, u8)>,
    pub left: (String, Vec<(String, u8)>),
    pub right: (String, Vec<(String, u8)>),
    pub image: Option<Image>,
    pub caption: String,
    pub quote: String,
    pub by: String,
    pub stats: Vec<Metric>,
    pub table: Vec<Vec<String>>,
    pub chart: Option<Chart>,
    pub notes: String,
}

pub fn parse_slides(v: &Value, cwd: &Path) -> Result<Vec<Slide>, String> {
    let arr = v.as_array().ok_or("`slides` must be an array")?;
    if arr.is_empty() {
        return Err("`slides` was empty".into());
    }
    let column = |c: Option<&Value>| -> (String, Vec<(String, u8)>) {
        let mut items = Vec::new();
        let heading = c.map(|c| str_of(c, "heading").to_string()).unwrap_or_default();
        list_items(c.and_then(|c| c.get("bullets")), 0, &mut items);
        (heading, items)
    };
    arr.iter()
        .enumerate()
        .map(|(i, s)| {
            let at = |e: String| format!("slide {}: {e}", i + 1);
            let mut bullets = Vec::new();
            list_items(s.get("bullets"), 0, &mut bullets);
            let image = match s.get("image").and_then(|v| v.as_str()) {
                Some(p) if !p.is_empty() => Some(load_image(cwd, p).map_err(at)?),
                _ => None,
            };
            let chart = match s.get("chart") {
                Some(c) if c.is_object() => Some(parse_chart(c).map_err(at)?),
                _ => None,
            };
            let table: Vec<Vec<String>> = s
                .get("table")
                .and_then(|t| t.get("rows").or(Some(t)))
                .and_then(|r| r.as_array())
                .map(|a| a.iter().map(|row| row.as_array().map(|c| c.iter().map(cell_text).collect()).unwrap_or_default()).collect())
                .unwrap_or_default();
            let stats: Vec<Metric> = s
                .get("stats")
                .and_then(|a| a.as_array())
                .map(|a| a.iter().map(|m| Metric { value: cell_text(m.get("value").unwrap_or(&Value::Null)), label: str_of(m, "label").into(), note: str_of(m, "note").into() }).collect())
                .unwrap_or_default();
            let mut slide = Slide {
                layout: str_of(s, "layout").to_lowercase(),
                title: str_of(s, "title").into(),
                subtitle: str_of(s, "subtitle").into(),
                bullets,
                left: column(s.get("left")),
                right: column(s.get("right")),
                image,
                caption: str_of(s, "caption").into(),
                quote: str_of(s, "quote").into(),
                by: str_of(s, "by").into(),
                stats,
                table,
                chart,
                notes: str_of(s, "notes").into(),
            };
            if slide.layout.is_empty() || slide.layout == "auto" {
                slide.layout = if i == 0 && slide.bullets.is_empty() && slide.chart.is_none() && slide.table.is_empty() {
                    "title"
                } else if !slide.quote.is_empty() {
                    "quote"
                } else if !slide.stats.is_empty() {
                    "stats"
                } else if slide.chart.is_some() {
                    "chart"
                } else if !slide.table.is_empty() {
                    "table"
                } else if !slide.left.1.is_empty() || !slide.right.1.is_empty() {
                    "two_column"
                } else if slide.image.is_some() {
                    "image"
                } else if slide.bullets.is_empty() && !slide.subtitle.is_empty() {
                    "section"
                } else {
                    "bullets"
                }
                .to_string();
            }
            Ok(slide)
        })
        .collect()
}

/// Slide points: separated by hairlines rather than bullets, sub-points
/// quieter beneath.
pub(super) fn points_html(items: &[(String, u8)]) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut h = String::from("<ul class=\"points\">");
    let mut open = false;
    for (text, l) in items {
        if *l == 0 {
            if open {
                h.push_str("</li>");
            }
            h.push_str(&format!("<li>{}", inline_html(text)));
            open = true;
        } else {
            h.push_str(&format!("<div class=\"sub\">{}</div>", inline_html(text)));
        }
    }
    if open {
        h.push_str("</li>");
    }
    h.push_str("</ul>");
    h
}

/// The deck's name, for slide footers: its title slide's title.
pub fn deck_name(slides: &[Slide]) -> String {
    slides.iter().find(|s| s.layout == "title").or(slides.first()).map(|s| plain(&s.title)).unwrap_or_default()
}

pub fn deck_html(slides: &[Slide], theme: &Theme) -> String {
    let t = theme;
    let css = format!(
        r#"{fonts}
@page {{ size: 338.67mm 190.5mm; margin: 0; }}
* {{ box-sizing: border-box; }}
html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; }}
body {{ margin: 0; font-family: {body}; color: #{ink}; background: #{paper}; font-optical-sizing: auto; font-kerning: normal; font-feature-settings: "kern", "liga", "calt", "ss01"; }}
.slide {{ width: 338.67mm; height: 190.5mm; position: relative; overflow: hidden; break-after: page; background: #{paper}; padding: 16mm 20mm 18mm; display: flex; flex-direction: column; }}
.slide h1 {{ font: 640 27pt/1.12 {heading}; letter-spacing: -0.024em; margin: 0 0 10mm; max-width: 82%; text-wrap: balance; }}
.lede {{ font: 400 15pt/1.4 {body}; color: #{muted}; margin: -6mm 0 9mm; max-width: 72%; text-wrap: balance; }}
.foot {{ position: absolute; left: 20mm; right: 20mm; bottom: 8mm; display: flex; justify-content: space-between; font: 600 7pt/1 {body}; letter-spacing: .13em; text-transform: uppercase; color: #{faint}; }}
.points {{ list-style: none; margin: 0; padding: 0; max-width: 78%; }}
.points > li {{ font: 400 19pt/1.32 {body}; padding: 4mm 0; border-top: 0.6pt solid #{line}; text-wrap: pretty; }}
.points > li:last-child {{ border-bottom: 0.6pt solid #{line}; }}
.points .sub {{ font-size: 13.5pt; color: #{muted}; margin-top: 1.5mm; }}
.hero {{ justify-content: flex-end; padding-bottom: 26mm; }}
.hero .mark {{ width: 12mm; height: 1.4pt; background: #{accent}; margin-bottom: 8mm; }}
.hero h1 {{ font-size: 46pt; line-height: 1.04; letter-spacing: -0.032em; margin: 0; max-width: 84%; }}
.hero .sub {{ font: 400 17pt/1.4 {body}; color: #{muted}; margin-top: 6mm; max-width: 70%; }}
.section {{ background: #{surface}; justify-content: center; }}
.section .num {{ font: 300 58pt/1 {numfont}; letter-spacing: -0.04em; color: #{accent}; margin-bottom: 6mm; font-variant-numeric: lining-nums; }}
.section h1 {{ font-size: 38pt; margin: 0; }}
.section .sub {{ font: 400 16pt/1.4 {body}; color: #{muted}; margin-top: 5mm; max-width: 65%; }}
.cols {{ display: grid; grid-template-columns: 1fr 1fr; gap: 16mm; }}
.cols h3 {{ font: 650 8pt/1.2 {body}; letter-spacing: .13em; text-transform: uppercase; color: #{accent}; margin: 0 0 1mm; }}
.cols .points {{ max-width: none; }}
.media {{ display: grid; grid-template-columns: 1.35fr 1fr; gap: 14mm; flex: 1; min-height: 0; align-items: center; }}
.media.solo {{ grid-template-columns: 1fr; }}
.media img {{ width: 100%; max-height: 118mm; object-fit: contain; }}
.media .caption {{ font: 400 12pt/1.45 {body}; color: #{muted}; margin-top: 5mm; }}
.quote {{ justify-content: center; }}
.quote blockquote {{ margin: 0; max-width: 84%; }}
.quote blockquote p {{ font: italic 400 33pt/1.24 {serif}; letter-spacing: -0.012em; margin: 0; text-indent: -0.42em; text-wrap: balance; }}
.quote blockquote p::before {{ content: "“"; color: #{accent}; }} .quote blockquote p::after {{ content: "”"; color: #{accent}; }}
.quote cite {{ display: block; margin-top: 9mm; font: 600 9pt/1.3 {body}; letter-spacing: .13em; text-transform: uppercase; font-style: normal; color: #{muted}; }}
.stats {{ display: grid; margin: auto 0; border-top: 0.9pt solid #{ink}; }}
.stat {{ padding: 7mm 10mm 0 0; }} .stat + .stat {{ padding-left: 10mm; border-left: 0.6pt solid #{line}; }}
.stat .l {{ font: 650 8pt/1.2 {body}; letter-spacing: .13em; text-transform: uppercase; color: #{muted}; }}
.stat .v {{ font: 300 54pt/1 {numfont}; letter-spacing: -0.035em; margin-top: 5mm; font-variant-numeric: lining-nums tabular-nums; }}
.stat .n {{ font: 400 12pt/1.4 {body}; color: #{muted}; margin-top: 3mm; }}
table {{ width: 100%; border-collapse: collapse; font-size: 13pt; line-height: 1.4; font-variant-numeric: tabular-nums lining-nums; }}
thead th {{ font: 650 8pt/1.2 {body}; letter-spacing: .12em; text-transform: uppercase; color: #{muted}; padding: 0 5mm 3mm; border-bottom: 0.9pt solid #{ink}; }}
td {{ padding: 3.2mm 5mm; border-bottom: 0.6pt solid #{line}; }}
th:first-child, td:first-child {{ padding-left: 0; }} th:last-child, td:last-child {{ padding-right: 0; }}
.left {{ text-align: left; }} .right {{ text-align: right; }} .center {{ text-align: center; }}
.chart {{ flex: 1; min-height: 0; display: flex; align-items: center; }} .chart svg {{ width: 100%; max-height: 118mm; }}
"#,
        fonts = font_face_css(),
        body = t.body_css,
        heading = t.heading_css,
        numfont = if t.serif_headings() { SANS_CSS } else { t.heading_css.as_str() },
        serif = SERIF_CSS,
        ink = t.ink,
        muted = t.muted,
        faint = t.faint,
        paper = t.paper,
        surface = t.surface,
        line = t.line,
        accent = t.accent,
    );
    let name = esc(&deck_name(slides));
    let mut body = String::new();
    let mut section = 0;
    for (i, s) in slides.iter().enumerate() {
        let foot = format!("<div class=\"foot\"><span>{name}</span><span>{}</span></div>", i + 1);
        let title = if s.title.is_empty() { String::new() } else { format!("<h1>{}</h1>", inline_html(&s.title)) };
        let lede = if s.subtitle.is_empty() { String::new() } else { format!("<div class=\"lede\">{}</div>", inline_html(&s.subtitle)) };
        let html = match s.layout.as_str() {
            "title" | "closing" => format!(
                "<section class=\"slide hero\"><div class=\"mark\"></div>{title}{}</section>",
                if s.subtitle.is_empty() { String::new() } else { format!("<div class=\"sub\">{}</div>", inline_html(&s.subtitle)) }
            ),
            "section" => {
                section += 1;
                format!(
                    "<section class=\"slide section\"><div class=\"num\">{section:02}</div>{title}{}{foot}</section>",
                    if s.subtitle.is_empty() { String::new() } else { format!("<div class=\"sub\">{}</div>", inline_html(&s.subtitle)) }
                )
            }
            "two_column" => format!(
                "<section class=\"slide\">{title}{lede}<div class=\"cols\"><div><h3>{}</h3>{}</div><div><h3>{}</h3>{}</div></div>{foot}</section>",
                inline_html(&s.left.0),
                points_html(&s.left.1),
                inline_html(&s.right.0),
                points_html(&s.right.1)
            ),
            "image" => {
                let side = !s.bullets.is_empty() || !s.caption.is_empty();
                format!(
                    "<section class=\"slide\">{title}<div class=\"media{}\">{}{}</div>{foot}</section>",
                    if side { "" } else { " solo" },
                    s.image.as_ref().map(|im| format!("<img src=\"{}\">", data_uri(im))).unwrap_or_default(),
                    if side { format!("<div>{}<div class=\"caption\">{}</div></div>", points_html(&s.bullets), inline_html(&s.caption)) } else { String::new() }
                )
            }
            "quote" => format!(
                "<section class=\"slide quote\"><blockquote><p>{}</p>{}</blockquote>{foot}</section>",
                inline_html(&s.quote),
                if s.by.is_empty() { String::new() } else { format!("<cite>{}</cite>", inline_html(&s.by)) }
            ),
            "stats" => format!(
                "<section class=\"slide\">{title}{lede}<div class=\"stats\" style=\"grid-template-columns:repeat({},1fr)\">{}</div>{foot}</section>",
                s.stats.len().clamp(1, 4),
                s.stats
                    .iter()
                    .take(4)
                    .map(|m| format!(
                        "<div class=\"stat\"><div class=\"l\">{}</div><div class=\"v\">{}</div>{}</div>",
                        inline_html(&m.label),
                        inline_html(&m.value),
                        if m.note.is_empty() { String::new() } else { format!("<div class=\"n\">{}</div>", inline_html(&m.note)) }
                    ))
                    .collect::<String>()
            ),
            "table" => format!("<section class=\"slide\">{title}{lede}{}{foot}</section>", table_html(&s.table, true, "", &[])),
            "chart" => format!(
                "<section class=\"slide\">{title}{lede}<div class=\"chart\">{}</div>{foot}</section>",
                s.chart.as_ref().map(|c| chart_svg(c, t, 980, 400)).unwrap_or_default()
            ),
            _ => format!("<section class=\"slide\">{title}{lede}{}{foot}</section>", points_html(&s.bullets)),
        };
        body.push_str(&html);
    }
    format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><style>{css}</style></head><body>{body}</body></html>")
}
