//! Part of `doc_design.rs`.

use super::*;

// ── HTML ─────────────────────────────────────────────────────────────────

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn inline_html(s: &str) -> String {
    spans(s)
        .into_iter()
        .map(|sp| {
            let mut t = esc(&sp.text).replace('\n', "<br>");
            if sp.code {
                t = format!("<code>{t}</code>");
            }
            if sp.italic {
                t = format!("<em>{t}</em>");
            }
            if sp.bold {
                t = format!("<strong>{t}</strong>");
            }
            if let Some(url) = sp.link {
                t = format!("<a href=\"{}\">{t}</a>", esc(&url));
            }
            t
        })
        .collect()
}

pub(super) fn data_uri(img: &Image) -> String {
    use base64::Engine;
    format!("data:{};base64,{}", img.mime, base64::engine::general_purpose::STANDARD.encode(&img.bytes))
}

/// The colour a callout's label takes: the only place tone shows.
pub fn tone_color(tone: &str) -> &'static str {
    match tone {
        "success" => "2F7D4F",
        "warning" => "A1590B",
        "danger" => "B42318",
        _ => "3451D1",
    }
}

pub fn looks_numeric(s: &str) -> bool {
    let t = s.trim().trim_start_matches(['$', '€', '£', '¥', '₹', '+', '-', '−', '(']).trim_end_matches(['%', 'x', 'k', 'K', 'M', 'B', ')']);
    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == ',' || c == '.') && t.chars().any(|c| c.is_ascii_digit())
}

/// Per column: right-aligned when its body cells are mostly numbers, so the
/// header sits over its figures.
pub fn column_align(rows: &[Vec<String>], header: bool, explicit: &[String]) -> Vec<&'static str> {
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    (0..cols)
        .map(|c| match explicit.get(c).map(|s| s.as_str()) {
            Some("right") => "right",
            Some("center") => "center",
            Some("left") => "left",
            _ => {
                let body: Vec<&String> = rows.iter().skip(if header { 1 } else { 0 }).filter_map(|r| r.get(c)).filter(|s| !s.trim().is_empty()).collect();
                let numeric = body.iter().filter(|s| looks_numeric(s)).count();
                if c > 0 && !body.is_empty() && numeric * 2 >= body.len() { "right" } else { "left" }
            }
        })
        .collect()
}

pub(super) fn table_html(rows: &[Vec<String>], header: bool, caption: &str, align: &[String]) -> String {
    let aligns = column_align(rows, header, align);
    let mut h = String::from("<table>");
    for (ri, row) in rows.iter().enumerate() {
        let head = header && ri == 0;
        h.push_str(if head { "<thead><tr>" } else { "<tr>" });
        for (ci, cell) in row.iter().enumerate() {
            let tag = if head { "th" } else { "td" };
            let a = aligns.get(ci).copied().unwrap_or("left");
            h.push_str(&format!("<{tag} class=\"{a}\">{}</{tag}>", inline_html(cell)));
        }
        h.push_str(if head { "</tr></thead><tbody>" } else { "</tr>" });
    }
    h.push_str("</tbody>");
    if !caption.is_empty() {
        h.push_str(&format!("<caption>{}</caption>", inline_html(caption)));
    }
    h.push_str("</table>");
    h
}

pub(super) fn list_html(items: &[(String, u8)], ordered: bool) -> String {
    let tag = if ordered { "ol" } else { "ul" };
    let mut h = format!("<{tag}>");
    let mut level = 0u8;
    for (i, (text, l)) in items.iter().enumerate() {
        while level < *l {
            h.push_str(&format!("<{tag}>"));
            level += 1;
        }
        while level > *l {
            h.push_str(&format!("</li></{tag}>"));
            level -= 1;
        }
        if i > 0 && items[i - 1].1 >= *l {
            h.push_str("</li>");
        }
        h.push_str(&format!("<li>{}", inline_html(text)));
    }
    if !items.is_empty() {
        h.push_str("</li>");
    }
    while level > 0 {
        h.push_str(&format!("</{tag}></li>"));
        level -= 1;
    }
    h.push_str(&format!("</{tag}>"));
    h
}

pub(super) fn metrics_html(items: &[Metric]) -> String {
    let mut h = format!("<div class=\"metrics\" style=\"grid-template-columns:repeat({},1fr)\">", items.len().clamp(1, 4));
    for m in items {
        h.push_str(&format!(
            "<div class=\"metric\"><div class=\"metric-label\">{}</div><div class=\"metric-value\">{}</div>{}</div>",
            inline_html(&m.label),
            inline_html(&m.value),
            if m.note.is_empty() { String::new() } else { format!("<div class=\"metric-note\">{}</div>", inline_html(&m.note)) }
        ));
    }
    h.push_str("</div>");
    h
}

pub(super) fn blocks_html(blocks: &[Block], theme: &Theme) -> String {
    let mut h = String::new();
    for b in blocks {
        match b {
            Block::Heading { text, level } => h.push_str(&format!("<h{l}>{}</h{l}>", inline_html(text), l = level + 1)),
            Block::Paragraph { text } => h.push_str(&format!("<p>{}</p>", inline_html(text))),
            Block::List { items, ordered } => h.push_str(&list_html(items, *ordered)),
            Block::Table { rows, header, caption, align } => h.push_str(&table_html(rows, *header, caption, align)),
            Block::Image { image, caption, width_pct } => {
                h.push_str(&format!("<figure><img src=\"{}\" style=\"width:{width_pct}%\">", data_uri(image)));
                if !caption.is_empty() {
                    h.push_str(&format!("<figcaption>{}</figcaption>", inline_html(caption)));
                }
                h.push_str("</figure>");
            }
            Block::Quote { text, by } => {
                h.push_str(&format!("<blockquote><p>{}</p>", inline_html(text)));
                if !by.is_empty() {
                    h.push_str(&format!("<cite>{}</cite>", inline_html(by)));
                }
                h.push_str("</blockquote>");
            }
            Block::Callout { tone, title, text } => {
                h.push_str("<aside class=\"callout\">");
                if !title.is_empty() {
                    h.push_str(&format!("<div class=\"callout-title\" style=\"color:#{}\">{}</div>", tone_color(tone), inline_html(title)));
                }
                h.push_str(&format!("<div>{}</div></aside>", inline_html(text)));
            }
            Block::Code { text, .. } => h.push_str(&format!("<pre><code>{}</code></pre>", esc(text))),
            Block::Metrics { items } => h.push_str(&metrics_html(items)),
            Block::Chart { chart } => {
                h.push_str("<figure class=\"chart\">");
                if !chart.title.is_empty() {
                    h.push_str(&format!("<div class=\"chart-title\">{}</div>", esc(&chart.title)));
                }
                h.push_str(&chart_svg(chart, theme, 640, 260));
                h.push_str("</figure>");
            }
            Block::Divider => h.push_str("<hr>"),
            Block::PageBreak => h.push_str("<div class=\"page-break\"></div>"),
        }
    }
    h
}

pub fn page_mm(meta: &DocMeta) -> (f32, f32) {
    let (w, h) = meta.page.unwrap_or(if meta.letter { (215.9, 279.4) } else { (210.0, 297.0) });
    if meta.landscape { (h, w) } else { (w, h) }
}

/// Text for CSS `content: "…"`.
pub(super) fn css_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ")
}

pub fn base_css(theme: &Theme, meta: &DocMeta) -> String {
    let (w, h) = page_mm(meta);
    let size = format!("{w}mm {h}mm");
    let t = theme;
    let running = if meta.footer.is_empty() { meta.title.clone() } else { meta.footer.clone() };
    format!(
        r#"{fonts}
@page {{ size: {size}; margin: 21mm 24mm 22mm;
  @top-left {{ content: "{running}"; font: 600 6.6pt/1 {body}; letter-spacing: .11em; text-transform: uppercase; color: #{faint}; vertical-align: bottom; padding-bottom: 6mm; }}
  @bottom-right {{ content: counter(page); font: 500 7.5pt/1 {body}; color: #{muted}; vertical-align: top; padding-top: 6mm; }} }}
@page :first {{ @top-left {{ content: none; }} {first_bottom} }}
* {{ box-sizing: border-box; }}
html {{ -webkit-print-color-adjust: exact; print-color-adjust: exact; background: #{paper}; }}
body {{ margin: 0; font: 400 10pt/1.62 {body}; color: #{ink}; background: #{paper}; font-optical-sizing: auto; font-kerning: normal; text-rendering: optimizeLegibility; font-feature-settings: "kern", "liga", "calt", "ss01"; hyphens: auto; }}
@media screen {{ body {{ width: {w}mm; min-height: {h}mm; padding: 21mm 24mm 22mm; }} }}
.masthead {{ margin: 0 0 24pt; }}
.eyebrow {{ font: 650 7pt/1 {body}; letter-spacing: .14em; text-transform: uppercase; color: #{accent}; margin: 0 0 11pt; }}
.doc-title {{ font: 650 26pt/1.1 {heading}; letter-spacing: -0.024em; color: #{ink}; margin: 0; text-wrap: balance; }}
.doc-subtitle {{ font: 400 12.5pt/1.45 {body}; color: #{muted}; margin: 8pt 0 0; max-width: 88%; text-wrap: balance; }}
.doc-meta {{ margin-top: 16pt; padding-top: 8pt; border-top: 0.6pt solid #{line}; font: 500 7.8pt/1.4 {body}; color: #{muted}; display: flex; gap: 18pt; }}
h2, h3, h4 {{ break-after: avoid; text-wrap: balance; }}
h2 {{ font: 640 14pt/1.25 {heading}; letter-spacing: -0.014em; color: #{ink}; margin: 26pt 0 8pt; }}
h3 {{ font: 620 11pt/1.3 {heading}; letter-spacing: -0.006em; color: #{ink}; margin: 18pt 0 5pt; }}
h4 {{ font: 650 7pt/1.3 {body}; letter-spacing: .12em; text-transform: uppercase; color: #{muted}; margin: 16pt 0 6pt; }}
.masthead + h2, .cover + h2 {{ margin-top: 0; }}
p {{ margin: 0 0 8pt; text-wrap: pretty; orphans: 3; widows: 3; }}
a {{ color: inherit; text-decoration: underline; text-decoration-color: #{accent}; text-decoration-thickness: 0.7pt; text-underline-offset: 2pt; }}
strong {{ font-weight: 640; }}
ul, ol {{ margin: 0 0 9pt; padding-left: 15pt; }}
ul {{ list-style-type: "–  "; }} ul ul {{ list-style-type: "·  "; }}
li {{ margin: 2.4pt 0; padding-left: 1pt; }}
li::marker {{ color: #{faint}; }}
ol > li::marker {{ color: #{muted}; font-weight: 550; font-variant-numeric: tabular-nums; }}
code {{ font: 0.88em/1 {mono}; background: #{surface}; padding: 0.6pt 3pt; border-radius: 2.5pt; }}
pre {{ background: #{surface}; border-radius: 4pt; padding: 10pt 12pt; font: 8.2pt/1.6 {mono}; white-space: pre-wrap; margin: 4pt 0 13pt; break-inside: avoid; }}
pre code {{ background: none; padding: 0; font-size: 1em; }}
table {{ width: 100%; border-collapse: collapse; margin: 6pt 0 15pt; font-size: 8.8pt; line-height: 1.45; font-variant-numeric: tabular-nums lining-nums; }}
thead th {{ font: 650 6.8pt/1.2 {body}; letter-spacing: .1em; text-transform: uppercase; color: #{muted}; padding: 0 9pt 6pt; border-bottom: 0.9pt solid #{ink}; vertical-align: bottom; }}
td {{ padding: 6pt 9pt; border-bottom: 0.5pt solid #{line}; vertical-align: top; }}
th:first-child, td:first-child {{ padding-left: 0; }} th:last-child, td:last-child {{ padding-right: 0; }}
.left {{ text-align: left; }} .right {{ text-align: right; }} .center {{ text-align: center; }}
thead {{ display: table-header-group; }} tr {{ break-inside: avoid; }}
caption {{ caption-side: bottom; text-align: left; font-size: 7.6pt; color: #{muted}; padding-top: 6pt; }}
figure {{ margin: 10pt 0 16pt; break-inside: avoid; }}
figure img {{ display: block; max-width: 100%; margin: 0 auto; }}
figcaption {{ font-size: 7.6pt; color: #{muted}; margin-top: 7pt; }}
blockquote {{ margin: 18pt 0 20pt; padding: 0 0 0 0.45em; break-inside: avoid; }}
blockquote p {{ font: italic 400 15pt/1.38 {serif}; letter-spacing: -0.006em; color: #{ink}; margin: 0; text-indent: -0.45em; text-wrap: balance; }}
blockquote p::before {{ content: "“"; color: #{accent}; }} blockquote p::after {{ content: "”"; color: #{accent}; }}
blockquote cite {{ display: block; margin-top: 8pt; font: 600 6.8pt/1.3 {body}; letter-spacing: .12em; text-transform: uppercase; font-style: normal; color: #{muted}; }}
.callout {{ background: #{surface}; border-radius: 4pt; padding: 10pt 13pt 11pt; margin: 6pt 0 14pt; break-inside: avoid; }}
.callout-title {{ font: 650 6.8pt/1.2 {body}; letter-spacing: .12em; text-transform: uppercase; margin-bottom: 4pt; }}
.callout > div:last-child {{ margin: 0; }}
.metrics {{ display: grid; margin: 12pt 0 20pt; border-top: 0.9pt solid #{ink}; break-inside: avoid; }}
.metric {{ padding: 9pt 14pt 0 0; }} .metric + .metric {{ padding-left: 14pt; border-left: 0.5pt solid #{line}; }}
.metric-label {{ font: 650 6.6pt/1.2 {body}; letter-spacing: .12em; text-transform: uppercase; color: #{muted}; }}
.metric-value {{ font: 560 21pt/1.1 {heading_num}; letter-spacing: -0.025em; margin-top: 7pt; font-variant-numeric: lining-nums tabular-nums; }}
.metric-note {{ font-size: 7.8pt; color: #{muted}; margin-top: 3pt; }}
.chart-title {{ font: 620 9pt/1.3 {body}; margin-bottom: 4pt; }}
.chart svg {{ display: block; width: 100%; height: auto; }}
hr {{ border: 0; border-top: 0.5pt solid #{line}; margin: 22pt 0; }}
.page-break {{ break-after: page; }}
.cover {{ height: {cover_h}mm; display: flex; flex-direction: column; break-after: page; }}
.cover-top {{ display: flex; justify-content: space-between; font: 600 6.8pt/1 {body}; letter-spacing: .13em; text-transform: uppercase; color: #{muted}; }}
.cover-main {{ margin: auto 0; padding-bottom: 14%; }}
.cover .doc-title {{ font-size: 38pt; line-height: 1.04; letter-spacing: -0.03em; max-width: 92%; }}
.cover .doc-subtitle {{ font-size: 14.5pt; margin-top: 14pt; max-width: 80%; }}
.cover-bottom {{ border-top: 0.6pt solid #{line}; padding-top: 8pt; display: flex; justify-content: space-between; font: 500 7.8pt/1.4 {body}; color: #{muted}; }}
"#,
        fonts = font_face_css(),
        size = size,
        running = css_str(&running),
        first_bottom = if meta.cover { "@bottom-right { content: none; }" } else { "" },
        body = t.body_css,
        heading = t.heading_css,
        // Big numbers read best in the sans, even under serif headings.
        heading_num = if t.serif_headings() { SANS_CSS } else { t.heading_css.as_str() },
        serif = SERIF_CSS,
        mono = MONO_CSS,
        ink = t.ink,
        muted = t.muted,
        faint = t.faint,
        paper = t.paper,
        accent = t.accent,
        surface = t.surface,
        line = t.line,
        w = w,
        h = h,
        cover_h = h - 43.5,
    )
}

pub fn document_html(meta: &DocMeta, blocks: &[Block], theme: &Theme) -> String {
    let mut head = String::new();
    let byline: Vec<String> = [meta.author.as_str(), meta.date.as_str()].iter().filter(|s| !s.is_empty()).map(|s| esc(s)).collect();
    if meta.cover {
        head.push_str("<section class=\"cover\">");
        head.push_str(&format!(
            "<div class=\"cover-top\"><span>{}</span><span>{}</span></div>",
            esc(if meta.eyebrow.is_empty() { &meta.author } else { &meta.eyebrow }),
            esc(&meta.date)
        ));
        head.push_str(&format!("<div class=\"cover-main\"><div class=\"doc-title\">{}</div>", inline_html(&meta.title)));
        if !meta.subtitle.is_empty() {
            head.push_str(&format!("<div class=\"doc-subtitle\">{}</div>", inline_html(&meta.subtitle)));
        }
        head.push_str("</div>");
        head.push_str(&format!(
            "<div class=\"cover-bottom\"><span>{}</span><span>{}</span></div></section>",
            esc(if meta.eyebrow.is_empty() { &meta.date } else { &meta.author }),
            esc(&meta.footer)
        ));
    } else if !meta.title.is_empty() {
        head.push_str("<header class=\"masthead\">");
        if !meta.eyebrow.is_empty() {
            head.push_str(&format!("<div class=\"eyebrow\">{}</div>", esc(&meta.eyebrow)));
        }
        head.push_str(&format!("<div class=\"doc-title\">{}</div>", inline_html(&meta.title)));
        if !meta.subtitle.is_empty() {
            head.push_str(&format!("<div class=\"doc-subtitle\">{}</div>", inline_html(&meta.subtitle)));
        }
        if !byline.is_empty() {
            head.push_str(&format!("<div class=\"doc-meta\">{}</div>", byline.iter().map(|b| format!("<span>{b}</span>")).collect::<String>()));
        }
        head.push_str("</header>");
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title><style>{}</style></head><body>{}{}</body></html>",
        esc(&meta.title),
        base_css(theme, meta),
        head,
        blocks_html(blocks, theme)
    )
}

/// A free-form graphic's HTML: the agent's page on a canvas of exactly
/// `w`×`h` CSS pixels, with the bundled fonts available.
pub fn canvas_html(html: &str, w: u32, h: u32) -> String {
    let t = html.trim_start().to_lowercase();
    if t.starts_with("<!doctype") || t.starts_with("<html") {
        return html.replacen("<head>", &format!("<head><style>{}</style>", font_face_css()), 1);
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><style>{}*{{box-sizing:border-box}}html,body{{margin:0;width:{w}px;height:{h}px;overflow:hidden}}body{{font-family:{SANS_CSS};font-optical-sizing:auto;font-kerning:normal}}</style></head><body>{html}</body></html>",
        font_face_css()
    )
}

/// The agent's own HTML: a full document is used as is; a fragment gets the
/// theme's stylesheet (fonts, type scale, tables, `.callout`, `.metrics`,
/// `.eyebrow`…), so it looks like everything else.
pub fn custom_html(html: &str, meta: &DocMeta, theme: &Theme) -> String {
    let t = html.trim_start().to_lowercase();
    if t.starts_with("<!doctype") || t.starts_with("<html") {
        // Still offer the bundled fonts to a full document.
        return html.replacen("<head>", &format!("<head><style>{}</style>", font_face_css()), 1);
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{}</title><style>{}</style></head><body>{html}</body></html>",
        esc(&meta.title),
        base_css(theme, meta)
    )
}
