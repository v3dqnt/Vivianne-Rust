//! Part of `documents.rs`.

use super::*;

// ── PPTX ──────────────────────────────────────────────────────────────────

/// XML-escape. Every string below is interpolated into markup, so an
/// unescaped `&` or `<` in user text produces a file PowerPoint refuses.
pub(super) fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

pub(super) const SLIDE_W: i64 = 12_192_000;
pub(super) const SLIDE_H: i64 = 6_858_000;
pub(super) const IN: f64 = 914_400.0;

pub(super) fn emu(inches: f64) -> i64 {
    (inches * IN) as i64
}

/// One paragraph of a text box.
pub(super) struct PPara {
    text: String,
    size: u32,
    color: String,
    bold: bool,
    italic: bool,
    font: String,
    bullet: Option<u8>,
    align: &'static str,
    space_before: u32,
    /// Letter-spacing in hundredths of a point (labels are tracked out).
    spacing: i32,
    caps: bool,
}

impl PPara {
    pub(super) fn new(text: &str, size: u32, color: &str, font: &str) -> PPara {
        PPara { text: text.to_string(), size, color: color.to_string(), bold: false, italic: false, font: font.to_string(), bullet: None, align: "l", space_before: 0, spacing: 0, caps: false }
    }
    pub(super) fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub(super) fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    pub(super) fn before(mut self, pts: u32) -> Self {
        self.space_before = pts;
        self
    }
    /// A small tracked-out uppercase label.
    pub(super) fn label(mut self) -> Self {
        self.caps = true;
        self.bold = true;
        self.spacing = 150;
        self
    }
    pub(super) fn tracking(mut self, spc: i32) -> Self {
        self.spacing = spc;
        self
    }
    /// `accent` colours links; `marker` colours bullets.
    pub(super) fn xml(&self, accent: &str, marker: &str) -> String {
        let ppr = match self.bullet {
            Some(l) => format!(
                "<a:pPr marL=\"{}\" indent=\"-228600\" algn=\"{}\"><a:spcBef><a:spcPts val=\"{}\"/></a:spcBef><a:buClr><a:srgbClr val=\"{marker}\"/></a:buClr><a:buFont typeface=\"Arial\"/><a:buChar char=\"–\"/></a:pPr>",
                228600 + l as i64 * 320040,
                self.align,
                self.space_before * 100,
            ),
            None => format!("<a:pPr algn=\"{}\"><a:spcBef><a:spcPts val=\"{}\"/></a:spcBef><a:buNone/></a:pPr>", self.align, self.space_before * 100),
        };
        let runs: String = dd::spans(&self.text)
            .iter()
            .map(|sp| {
                let font = if sp.code { "Consolas".to_string() } else { self.font.clone() };
                format!(
                    "<a:r><a:rPr lang=\"en-US\" sz=\"{}\" b=\"{}\" i=\"{}\"{}{}{} dirty=\"0\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"{}\"/><a:cs typeface=\"{}\"/></a:rPr><a:t>{}</a:t></a:r>",
                    self.size,
                    if self.bold || sp.bold { 1 } else { 0 },
                    if self.italic || sp.italic { 1 } else { 0 },
                    if sp.link.is_some() { " u=\"sng\"" } else { "" },
                    if self.caps { " cap=\"all\"" } else { "" },
                    if self.spacing != 0 { format!(" spc=\"{}\"", self.spacing) } else { String::new() },
                    if sp.link.is_some() { accent } else { &self.color },
                    xml_escape(&font),
                    xml_escape(&font),
                    xml_escape(&sp.text)
                )
            })
            .collect();
        format!("<a:p>{ppr}{runs}<a:endParaRPr lang=\"en-US\" sz=\"{}\" dirty=\"0\"/></a:p>", self.size)
    }
}

pub(super) struct SlideXml {
    shapes: String,
    next_id: u32,
    /// (relationship id, media part name)
    media: Vec<(String, String)>,
    accent: String,
    marker: String,
}

impl SlideXml {
    pub(super) fn id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }
    pub(super) fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, fill: &str) {
        let id = self.id();
        self.shapes.push_str(&format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"Shape {id}\"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:solidFill><a:srgbClr val=\"{fill}\"/></a:solidFill><a:ln><a:noFill/></a:ln></p:spPr></p:sp>"
        ));
    }
    /// A hairline: a thin rectangle reads the same in every viewer.
    pub(super) fn rule(&mut self, x: i64, y: i64, w: i64, weight_pt: f64, color: &str) {
        self.rect(x, y, w, (weight_pt * 12_700.0) as i64, color);
    }
    pub(super) fn text(&mut self, x: i64, y: i64, w: i64, h: i64, paras: &[PPara], anchor: &str, name: &str) {
        let id = self.id();
        let body: String = paras.iter().map(|p| p.xml(&self.accent, &self.marker)).collect();
        let body = if body.is_empty() { "<a:p><a:endParaRPr lang=\"en-US\"/></a:p>".to_string() } else { body };
        self.shapes.push_str(&format!(
            "<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name} {id}\"/><p:cNvSpPr txBox=\"1\"/><p:nvPr/></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom><a:noFill/></p:spPr><p:txBody><a:bodyPr wrap=\"square\" lIns=\"0\" tIns=\"0\" rIns=\"0\" bIns=\"0\" anchor=\"{anchor}\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{body}</p:txBody></p:sp>"
        ));
    }
    pub(super) fn picture(&mut self, part: String, x: i64, y: i64, w: i64, h: i64) {
        let id = self.id();
        let rid = format!("rId{}", self.media.len() + 2);
        self.media.push((rid.clone(), part));
        self.shapes.push_str(&format!(
            "<p:pic><p:nvPicPr><p:cNvPr id=\"{id}\" name=\"Picture {id}\"/><p:cNvPicPr><a:picLocks noChangeAspect=\"1\"/></p:cNvPicPr><p:nvPr/></p:nvPicPr><p:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></p:blipFill><p:spPr><a:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></p:spPr></p:pic>"
        ));
    }
    /// The document table, in PowerPoint: small tracked header over an ink
    /// rule, hairlines between rows, numbers right-aligned under their headers.
    pub(super) fn table(&mut self, rows: &[Vec<String>], x: i64, y: i64, w: i64, theme: &Theme) {
        let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
        let col_w = w / cols as i64;
        let row_h = emu(0.46);
        let size = if rows.len() > 9 { 1200 } else { 1400 };
        let aligns = dd::column_align(rows, true, &[]);
        let id = self.id();
        let grid: String = (0..cols).map(|_| format!("<a:gridCol w=\"{col_w}\"/>")).collect();
        let body: String = rows
            .iter()
            .enumerate()
            .map(|(ri, row)| {
                let head = ri == 0;
                let cells: String = (0..cols)
                    .map(|ci| {
                        let t = row.get(ci).cloned().unwrap_or_default();
                        let mut p = if head { PPara::new(&t, 1000, &theme.muted, &theme.body_font).label() } else { PPara::new(&t, size, &theme.ink, &theme.body_font) };
                        p.align = match aligns.get(ci).copied() {
                            Some("right") => "r",
                            Some("center") => "ctr",
                            _ => "l",
                        };
                        let (bw, bc) = if head { (12700, theme.ink.as_str()) } else { (6350, theme.line.as_str()) };
                        let mar_l = if ci == 0 { 0 } else { 91440 };
                        let mar_r = if ci + 1 == cols { 0 } else { 91440 };
                        format!(
                            "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/>{}</a:txBody><a:tcPr marL=\"{mar_l}\" marR=\"{mar_r}\" marT=\"45720\" marB=\"45720\" anchor=\"{}\"><a:lnL w=\"0\"><a:noFill/></a:lnL><a:lnR w=\"0\"><a:noFill/></a:lnR><a:lnT w=\"0\"><a:noFill/></a:lnT><a:lnB w=\"{bw}\"><a:solidFill><a:srgbClr val=\"{bc}\"/></a:solidFill></a:lnB><a:noFill/></a:tcPr></a:tc>",
                            p.xml(&theme.accent, &theme.faint),
                            if head { "b" } else { "ctr" }
                        )
                    })
                    .collect();
                format!("<a:tr h=\"{row_h}\">{cells}</a:tr>")
            })
            .collect();
        let h = row_h * rows.len() as i64;
        self.shapes.push_str(&format!(
            "<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Table {id}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{h}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr/><a:tblGrid>{grid}</a:tblGrid>{body}</a:tbl></a:graphicData></a:graphic></p:graphicFrame>"
        ));
    }
}

/// Fit `w`×`h` pixels inside a box, keeping the aspect ratio, centred.
pub(super) fn fit(w_px: u32, h_px: u32, x: i64, y: i64, bw: i64, bh: i64) -> (i64, i64, i64, i64) {
    let ar = w_px.max(1) as f64 / h_px.max(1) as f64;
    let (mut w, mut h) = (bw as f64, bw as f64 / ar);
    if h > bh as f64 {
        h = bh as f64;
        w = h * ar;
    }
    (x + (bw - w as i64) / 2, y + (bh - h as i64) / 2, w as i64, h as i64)
}

pub(super) struct Media {
    part: String,
    bytes: Vec<u8>,
}

/// One slide, typography-led: the same system as the PDF deck (`deck_html`).
pub(super) fn slide_xml(i: usize, s: &Slide, deck: &str, section_no: usize, theme: &Theme, media: &mut Vec<Media>, notes: &mut Vec<String>) -> Result<SlideXml, String> {
    let (ink, muted, faint, line) = (theme.ink.clone(), theme.muted.clone(), theme.faint.clone(), theme.line.clone());
    let hero = matches!(s.layout.as_str(), "title" | "closing");
    let section = s.layout == "section";
    let slide_bg = if section { theme.surface.clone() } else { theme.paper.clone() };
    let mut x = SlideXml { shapes: String::new(), next_id: 1, media: Vec::new(), accent: theme.accent.clone(), marker: faint.clone() };
    let m = emu(0.8);
    let cw = SLIDE_W - 2 * m;
    let hf = theme.heading_font.clone();
    let bf = theme.body_font.clone();
    // Big numbers in the sans even under serif headings.
    let nf = if theme.serif_headings() { bf.clone() } else { hf.clone() };

    let mut add_media = |x: &mut SlideXml, bytes: Vec<u8>, ext: &str, bx: (i64, i64, i64, i64), px: (u32, u32)| {
        let part = format!("image{}.{ext}", media.len() + 1);
        media.push(Media { part: part.clone(), bytes });
        let (px_x, px_y, pw, ph) = fit(px.0, px.1, bx.0, bx.1, bx.2, bx.3);
        x.picture(part, px_x, px_y, pw, ph);
    };
    let title_box = |x: &mut SlideXml| {
        if !s.title.is_empty() {
            x.text(m, emu(0.62), cw * 85 / 100, emu(1.0), &[PPara::new(&s.title, 2800, &ink, &hf).bold().tracking(-40)], "t", "Title");
        }
    };
    let lede = |x: &mut SlideXml| -> i64 {
        if s.subtitle.is_empty() {
            return 0;
        }
        x.text(m, emu(1.5), cw * 72 / 100, emu(0.6), &[PPara::new(&s.subtitle, 1500, &muted, &bf)], "t", "Lede");
        emu(0.55)
    };
    // Points: hairlines between them rather than bullets.
    let points = |x: &mut SlideXml, items: &[(String, u8)], left: i64, top: i64, width: i64, size: u32| {
        let mut y = top;
        let tops: Vec<usize> = items.iter().enumerate().filter(|(_, (_, l))| *l == 0).map(|(k, _)| k).collect();
        for (n, &k) in tops.iter().enumerate() {
            let end = tops.get(n + 1).copied().unwrap_or(items.len());
            let subs: Vec<&(String, u8)> = items[k + 1..end].iter().collect();
            let h = emu(0.62) + subs.len() as i64 * emu(0.32);
            x.rule(left, y, width, 0.6, &line);
            let mut paras = vec![PPara::new(&items[k].0, size, &ink, &bf)];
            for (t, _) in &subs {
                paras.push(PPara::new(t, size - 550, &muted, &bf).before(3));
            }
            x.text(left, y + emu(0.14), width, h - emu(0.14), &paras, "t", "Point");
            y += h;
        }
        if !tops.is_empty() {
            x.rule(left, y, width, 0.6, &line);
        }
    };
    let body_top = emu(1.95);
    let body_h = SLIDE_H - body_top - emu(0.85);

    match s.layout.as_str() {
        "title" | "closing" => {
            x.rule(m, emu(3.55), emu(0.5), 1.5, &theme.accent);
            x.text(m, emu(3.75), cw * 85 / 100, emu(1.7), &[PPara::new(&s.title, 4600, &ink, &hf).bold().tracking(-60)], "t", "Title");
            if !s.subtitle.is_empty() {
                x.text(m, emu(5.45), cw * 70 / 100, emu(0.9), &[PPara::new(&s.subtitle, 1700, &muted, &bf)], "t", "Subtitle");
            }
        }
        "section" => {
            x.text(m, emu(2.2), cw, emu(1.0), &[PPara::new(&format!("{section_no:02}"), 5400, &theme.accent, &nf).tracking(-80)], "b", "Number");
            x.text(m, emu(3.3), cw * 80 / 100, emu(1.0), &[PPara::new(&s.title, 3800, &ink, &hf).bold().tracking(-50)], "t", "Title");
            if !s.subtitle.is_empty() {
                x.text(m, emu(4.35), cw * 65 / 100, emu(0.8), &[PPara::new(&s.subtitle, 1600, &muted, &bf)], "t", "Subtitle");
            }
        }
        "two_column" => {
            title_box(&mut x);
            let off = lede(&mut x);
            let gap = emu(0.7);
            let colw = (cw - gap) / 2;
            for (k, (heading, items)) in [&s.left, &s.right].into_iter().enumerate() {
                let cx = m + k as i64 * (colw + gap);
                if !heading.is_empty() {
                    x.text(cx, body_top + off, colw, emu(0.35), &[PPara::new(heading, 1000, &theme.accent, &bf).label()], "b", "Heading");
                }
                points(&mut x, items, cx, body_top + off + emu(0.45), colw, 1800);
            }
        }
        "image" => {
            title_box(&mut x);
            let side = !s.bullets.is_empty() || !s.caption.is_empty();
            let bx = if side { (m, body_top, cw * 57 / 100, body_h) } else { (m, body_top, cw, body_h) };
            if let Some(img) = &s.image {
                let (bytes, ext) = office_image(img)?;
                add_media(&mut x, bytes, ext, bx, (img.width, img.height));
            }
            if side {
                let tx = m + cw * 57 / 100 + emu(0.5);
                let tw = SLIDE_W - tx - m;
                points(&mut x, &s.bullets, tx, body_top + emu(0.4), tw, 1700);
                if !s.caption.is_empty() {
                    let ty = body_top + emu(0.6) + s.bullets.iter().filter(|(_, l)| *l == 0).count() as i64 * emu(0.62);
                    x.text(tx, ty, tw, emu(1.2), &[PPara::new(&s.caption, 1200, &muted, &bf)], "t", "Caption");
                }
            }
        }
        "quote" => {
            let mut paras = vec![PPara::new(&format!("“{}”", s.quote), 3200, &ink, if theme.serif_headings() { &hf } else { "Georgia" }).italic().tracking(-20)];
            if !s.by.is_empty() {
                paras.push(PPara::new(&s.by, 1000, &muted, &bf).label().before(24));
            }
            x.text(m, emu(1.6), cw * 85 / 100, emu(4.2), &paras, "ctr", "Quote");
        }
        "stats" => {
            title_box(&mut x);
            let off = lede(&mut x);
            let n = s.stats.len().clamp(1, 4) as i64;
            let w = cw / n;
            let top = emu(2.7) + off;
            x.rule(m, top, cw, 1.0, &ink);
            for (k, st) in s.stats.iter().take(4).enumerate() {
                let sx = m + k as i64 * w;
                if k > 0 {
                    x.rect(sx, top + emu(0.12), 6350, emu(2.0), &line);
                }
                let pad = if k == 0 { 0 } else { emu(0.3) };
                let mut paras = vec![PPara::new(&st.label, 1000, &muted, &bf).label(), PPara::new(&st.value, 5400, &ink, &nf).tracking(-80).before(10)];
                if !st.note.is_empty() {
                    paras.push(PPara::new(&st.note, 1200, &muted, &bf).before(6));
                }
                x.text(sx + pad, top + emu(0.25), w - pad - emu(0.2), emu(2.2), &paras, "t", "Stat");
            }
        }
        "table" => {
            title_box(&mut x);
            let off = lede(&mut x);
            if !s.table.is_empty() {
                x.table(&s.table, m, body_top + off, cw, theme);
            }
        }
        "chart" => {
            title_box(&mut x);
            let off = lede(&mut x);
            if let Some(c) = &s.chart {
                match dd::chart_png(c, theme, 1100, 440) {
                    Ok(png) => add_media(&mut x, png, "png", (m, body_top + off, cw, body_h - off), (2200, 880)),
                    Err(e) => {
                        notes.push(format!("slide {}: the chart is a table because {e}", i + 1));
                        let mut rows = vec![std::iter::once(String::new()).chain(c.series.iter().map(|s| s.name.clone())).collect::<Vec<_>>()];
                        for (k, l) in c.labels.iter().enumerate() {
                            rows.push(std::iter::once(l.clone()).chain(c.series.iter().map(|s| s.values.get(k).map(|v| v.to_string()).unwrap_or_default())).collect());
                        }
                        x.table(&rows, m, body_top + off, cw, theme);
                    }
                }
            }
        }
        _ => {
            title_box(&mut x);
            let off = lede(&mut x);
            points(&mut x, &s.bullets, m, body_top + off, cw * 78 / 100, 1900);
        }
    }
    if !hero {
        // A quiet footer: the deck's name and the slide number.
        let foot = |t: &str, align: &'static str| PPara { align, ..PPara::new(t, 800, &faint, &bf).label() };
        x.text(m, SLIDE_H - emu(0.5), cw / 2, emu(0.25), &[foot(deck, "l")], "b", "Footer");
        x.text(m + cw / 2, SLIDE_H - emu(0.5), cw / 2, emu(0.25), &[foot(&(i + 1).to_string(), "r")], "b", "Slide Number");
    }
    x.shapes = format!("<p:bg><p:bgPr><a:solidFill><a:srgbClr val=\"{slide_bg}\"/></a:solidFill><a:effectLst/></p:bgPr></p:bg>{}", x.shapes);
    Ok(x)
}

pub(super) fn theme_xml(theme: &Theme) -> String {
    let p = theme.palette();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Vivianne">
<a:themeElements>
<a:clrScheme name="Vivianne"><a:dk1><a:srgbClr val="{ink}"/></a:dk1><a:lt1><a:srgbClr val="FFFFFF"/></a:lt1><a:dk2><a:srgbClr val="{ink}"/></a:dk2><a:lt2><a:srgbClr val="{surface}"/></a:lt2><a:accent1><a:srgbClr val="{a1}"/></a:accent1><a:accent2><a:srgbClr val="{a2}"/></a:accent2><a:accent3><a:srgbClr val="{a3}"/></a:accent3><a:accent4><a:srgbClr val="{a4}"/></a:accent4><a:accent5><a:srgbClr val="{a5}"/></a:accent5><a:accent6><a:srgbClr val="{a6}"/></a:accent6><a:hlink><a:srgbClr val="{a1}"/></a:hlink><a:folHlink><a:srgbClr val="{a2}"/></a:folHlink></a:clrScheme>
<a:fontScheme name="Vivianne"><a:majorFont><a:latin typeface="{hf}"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont><a:minorFont><a:latin typeface="{bf}"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont></a:fontScheme>
<a:fmtScheme name="Office">
<a:fillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:fillStyleLst>
<a:lnStyleLst><a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln><a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln></a:lnStyleLst>
<a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst>
<a:bgFillStyleLst><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:bgFillStyleLst>
</a:fmtScheme>
</a:themeElements>
</a:theme>"#,
        ink = theme.ink,
        surface = theme.surface,
        a1 = p[0],
        a2 = p[1],
        a3 = p[2],
        a4 = p[3],
        a5 = p[4],
        a6 = p[5],
        hf = xml_escape(&theme.heading_font),
        bf = xml_escape(&theme.body_font),
    )
}

pub(super) const SLIDE_MASTER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldMaster xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
<p:cSld><p:spTree>
<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
</p:spTree></p:cSld>
<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2" accent3="accent3" accent4="accent4" accent5="accent5" accent6="accent6" hlink="hlink" folHlink="folHlink"/>
<p:sldLayoutIdLst><p:sldLayoutId id="2147483649" r:id="rId1"/></p:sldLayoutIdLst>
</p:sldMaster>"#;

pub(super) const SLIDE_LAYOUT_XML: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sldLayout xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" type="blank" preserve="1">
<p:cSld name="Blank"><p:spTree>
<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
</p:spTree></p:cSld>
<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:sldLayout>"#;

pub(super) fn build_pptx(path: &Path, slides: &[Slide], theme: &Theme, notes: &mut Vec<String>) -> Result<(), String> {
    use zip::write::SimpleFileOptions;

    let mut media: Vec<Media> = Vec::new();
    let mut built: Vec<SlideXml> = Vec::new();
    let deck = dd::deck_name(slides);
    let mut section_no = 0;
    for (i, s) in slides.iter().enumerate() {
        if s.layout == "section" {
            section_no += 1;
        }
        built.push(slide_xml(i, s, &deck, section_no, theme, &mut media, notes)?);
    }

    let file = std::fs::File::create(path).map_err(|e| format!("couldn't create file: {e}"))?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, data: &[u8]| -> Result<(), String> {
        zip.start_file(name, opts).map_err(|e| format!("zip {name}: {e}"))?;
        zip.write_all(data).map_err(|e| format!("zip write {name}: {e}"))?;
        Ok(())
    };

    // Every part must be declared or PowerPoint calls the file corrupt.
    let slide_overrides: String = (1..=built.len())
        .map(|i| format!(r#"<Override PartName="/ppt/slides/slide{i}.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slide+xml"/>"#))
        .collect();
    add(
        "[Content_Types].xml",
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Default Extension="png" ContentType="image/png"/>
<Default Extension="jpeg" ContentType="image/jpeg"/>
<Default Extension="gif" ContentType="image/gif"/>
<Override PartName="/ppt/presentation.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"/>
<Override PartName="/ppt/slideMasters/slideMaster1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml"/>
<Override PartName="/ppt/slideLayouts/slideLayout1.xml" ContentType="application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml"/>
<Override PartName="/ppt/theme/theme1.xml" ContentType="application/vnd.openxmlformats-officedocument.theme+xml"/>
{slide_overrides}
</Types>"#
        )
        .as_bytes(),
    )?;
    add(
        "_rels/.rels",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="ppt/presentation.xml"/>
</Relationships>"#,
    )?;
    // Slide ids start at 256: PowerPoint reserves lower values.
    let sld_id_list: String = (1..=built.len()).map(|i| format!(r#"<p:sldId id="{}" r:id="rId{}"/>"#, 255 + i, i + 1)).collect();
    add(
        "ppt/presentation.xml",
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:presentation xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
<p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/></p:sldMasterIdLst>
<p:sldIdLst>{sld_id_list}</p:sldIdLst>
<p:sldSz cx="{SLIDE_W}" cy="{SLIDE_H}"/><p:notesSz cx="6858000" cy="9144000"/>
</p:presentation>"#
        )
        .as_bytes(),
    )?;
    let pres_rels: String = (1..=built.len())
        .map(|i| format!(r#"<Relationship Id="rId{}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide" Target="slides/slide{i}.xml"/>"#, i + 1))
        .collect();
    add(
        "ppt/_rels/presentation.xml.rels",
        format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="slideMasters/slideMaster1.xml"/>
{pres_rels}
</Relationships>"#
        )
        .as_bytes(),
    )?;
    add("ppt/theme/theme1.xml", theme_xml(theme).as_bytes())?;
    add("ppt/slideMasters/slideMaster1.xml", SLIDE_MASTER_XML.as_bytes())?;
    add(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme" Target="../theme/theme1.xml"/>
</Relationships>"#,
    )?;
    add("ppt/slideLayouts/slideLayout1.xml", SLIDE_LAYOUT_XML.as_bytes())?;
    add(
        "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster" Target="../slideMasters/slideMaster1.xml"/>
</Relationships>"#,
    )?;
    for m in &media {
        add(&format!("ppt/media/{}", m.part), &m.bytes)?;
    }

    for (i, s) in built.iter().enumerate() {
        let xml = format!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<p:sld xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">
<p:cSld>{bg}<p:spTree>
<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>
<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/><a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>
{shapes}
</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>
</p:sld>"#,
            // The background is the first thing in the slide's shapes string.
            bg = &s.shapes[..s.shapes.find("</p:bg>").map(|e| e + "</p:bg>".len()).unwrap_or(0)],
            shapes = &s.shapes[s.shapes.find("</p:bg>").map(|e| e + "</p:bg>".len()).unwrap_or(0)..],
        );
        add(&format!("ppt/slides/slide{}.xml", i + 1), xml.as_bytes())?;
        let media_rels: String = s
            .media
            .iter()
            .map(|(rid, part)| format!(r#"<Relationship Id="{rid}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="../media/{part}"/>"#))
            .collect();
        add(
            &format!("ppt/slides/_rels/slide{}.xml.rels", i + 1),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout" Target="../slideLayouts/slideLayout1.xml"/>
{media_rels}
</Relationships>"#
            )
            .as_bytes(),
        )?;
    }
    zip.finish().map_err(|e| format!("zip finish: {e}"))?;
    Ok(())
}
