//! Part of `documents.rs`.

use super::*;

// ── PDF fallback (no browser) ────────────────────────────────────────────

pub(super) const PDF_PAGE_W_MM: f32 = 210.0;
pub(super) const PDF_PAGE_H_MM: f32 = 297.0;
pub(super) const PDF_MARGIN_MM: f32 = 20.0;
/// Rough characters-per-line at body size; printpdf does no line breaking.
pub(super) const PDF_WRAP_CHARS: usize = 95;

pub(super) fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut current = String::new();
        for word in para.split_whitespace() {
            if current.is_empty() {
                current = word.to_string();
            } else if current.len() + 1 + word.len() <= width {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            }
        }
        lines.push(current);
    }
    lines
}

/// Plain text, built-in Helvetica: only used when no browser is installed.
pub(super) fn build_pdf_plain(title: &str, blocks: &[Block]) -> Result<Vec<u8>, String> {
    use printpdf::*;

    let mut doc = PdfDocument::new(title);
    let mut pages: Vec<PdfPage> = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut y = PDF_PAGE_H_MM - PDF_MARGIN_MM;

    macro_rules! ensure_space {
        ($needed:expr) => {
            if y - $needed < PDF_MARGIN_MM {
                pages.push(PdfPage::new(Mm(PDF_PAGE_W_MM), Mm(PDF_PAGE_H_MM), std::mem::take(&mut ops)));
                y = PDF_PAGE_H_MM - PDF_MARGIN_MM;
            }
        };
    }
    let write_line = |ops: &mut Vec<Op>, y: f32, text: &str, size: f32, bold: bool| {
        ops.extend_from_slice(&[
            Op::StartTextSection,
            Op::SetTextCursor { pos: Point::new(Mm(PDF_MARGIN_MM), Mm(y)) },
            Op::SetFont { font: PdfFontHandle::Builtin(if bold { BuiltinFont::HelveticaBold } else { BuiltinFont::Helvetica }), size: Pt(size) },
            Op::SetFillColor { col: Color::Rgb(Rgb { r: 0.0, g: 0.0, b: 0.0, icc_profile: None }) },
            Op::ShowText { items: vec![TextItem::Text(text.to_string())] },
            Op::EndTextSection,
        ]);
    };
    let para = |pages: &mut Vec<PdfPage>, ops: &mut Vec<Op>, y: &mut f32, text: &str, size: f32, bold: bool, indent: &str| {
        for (i, line) in wrap(text, PDF_WRAP_CHARS - indent.len()).into_iter().enumerate() {
            if *y - 6.0 < PDF_MARGIN_MM {
                pages.push(PdfPage::new(Mm(PDF_PAGE_W_MM), Mm(PDF_PAGE_H_MM), std::mem::take(ops)));
                *y = PDF_PAGE_H_MM - PDF_MARGIN_MM;
            }
            let lead = if i == 0 { indent.to_string() } else { " ".repeat(indent.chars().count()) };
            write_line(ops, *y, &format!("{lead}{line}"), size, bold);
            *y -= size * 0.5;
        }
        *y -= 3.0;
    };

    if !title.is_empty() {
        ensure_space!(14.0);
        write_line(&mut ops, y, title, 22.0, true);
        y -= 14.0;
    }
    for block in blocks {
        match block {
            Block::Heading { text, level } => {
                y -= 4.0;
                para(&mut pages, &mut ops, &mut y, &dd::plain(text), match level { 1 => 16.0, 2 => 13.5, _ => 12.0 }, true, "");
            }
            Block::Paragraph { text } => para(&mut pages, &mut ops, &mut y, &dd::plain(text), 11.0, false, ""),
            Block::List { items, ordered } => {
                for (i, (t, l)) in items.iter().enumerate() {
                    let pad = "    ".repeat(*l as usize);
                    let mark = if *ordered { format!("{pad}{}. ", i + 1) } else { format!("{pad}•  ") };
                    para(&mut pages, &mut ops, &mut y, &dd::plain(t), 11.0, false, &mark);
                }
            }
            Block::Table { rows, .. } => {
                for row in rows {
                    para(&mut pages, &mut ops, &mut y, &row.iter().map(|c| dd::plain(c)).collect::<Vec<_>>().join("  |  "), 10.0, false, "");
                }
            }
            Block::Quote { text, by } => para(&mut pages, &mut ops, &mut y, &format!("\"{}\" {}", dd::plain(text), by), 11.0, false, "    "),
            Block::Callout { title, text, .. } => para(&mut pages, &mut ops, &mut y, &format!("{} {}", dd::plain(title), dd::plain(text)), 11.0, false, "  > "),
            Block::Code { text, .. } => para(&mut pages, &mut ops, &mut y, text, 9.5, false, "    "),
            Block::Metrics { items } => {
                for m in items {
                    para(&mut pages, &mut ops, &mut y, &format!("{}: {} {}", m.label, m.value, m.note), 11.0, true, "");
                }
            }
            Block::Chart { chart } => {
                para(&mut pages, &mut ops, &mut y, &chart.title, 11.0, true, "");
                for (i, l) in chart.labels.iter().enumerate() {
                    let vals: Vec<String> = chart.series.iter().map(|s| s.values.get(i).map(|v| v.to_string()).unwrap_or_default()).collect();
                    para(&mut pages, &mut ops, &mut y, &format!("{l}: {}", vals.join(", ")), 10.0, false, "  ");
                }
            }
            Block::Image { caption, .. } => para(&mut pages, &mut ops, &mut y, &format!("[image] {caption}"), 10.0, false, ""),
            Block::Divider => y -= 6.0,
            Block::PageBreak => {
                pages.push(PdfPage::new(Mm(PDF_PAGE_W_MM), Mm(PDF_PAGE_H_MM), std::mem::take(&mut ops)));
                y = PDF_PAGE_H_MM - PDF_MARGIN_MM;
            }
        }
    }
    pages.push(PdfPage::new(Mm(PDF_PAGE_W_MM), Mm(PDF_PAGE_H_MM), ops));
    let mut warnings = Vec::new();
    Ok(doc.with_pages(pages).save(&PdfSaveOptions::default(), &mut warnings))
}
