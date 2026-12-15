//! Part of `documents.rs`.

use super::*;

// ── DOCX ──────────────────────────────────────────────────────────────────

/// Twips (1/20 pt) per millimetre, and EMU per millimetre.
pub(super) const TWIP_MM: f32 = 56.692;
pub(super) const EMU_MM: u32 = 36_000;

pub(super) fn docx_runs(text: &str, size: Option<usize>, color: Option<&str>, theme: &Theme) -> Vec<docx_rs::ParagraphChild> {
    use docx_rs::*;
    dd::spans(text)
        .into_iter()
        .map(|sp| {
            let mut r = Run::new().add_text(sp.text.clone());
            if let Some(s) = size {
                r = r.size(s);
            }
            if sp.bold {
                r = r.bold();
            }
            if sp.italic {
                r = r.italic();
            }
            if sp.code {
                r = r
                    .fonts(RunFonts::new().ascii("Consolas").hi_ansi("Consolas").cs("Consolas"))
                    .shading(Shading::new().shd_type(ShdType::Clear).color("auto").fill(theme.surface.clone()));
            }
            match (&sp.link, color) {
                (Some(url), _) => ParagraphChild::Hyperlink(
                    Hyperlink::new(url.clone(), HyperlinkType::External).add_run(r.color(theme.accent.clone()).underline("single")),
                ),
                (None, Some(c)) => ParagraphChild::Run(Box::new(r.color(c))),
                (None, None) => ParagraphChild::Run(Box::new(r)),
            }
        })
        .collect()
}

pub(super) fn docx_para(text: &str, size: Option<usize>, color: Option<&str>, theme: &Theme) -> docx_rs::Paragraph {
    let mut p = docx_rs::Paragraph::new();
    for child in docx_runs(text, size, color, theme) {
        p = match child {
            docx_rs::ParagraphChild::Run(r) => p.add_run(*r),
            docx_rs::ParagraphChild::Hyperlink(h) => p.add_hyperlink(h),
            _ => p,
        };
    }
    p
}

/// A one-cell table: the shape Word gives callouts, quotes and code.
pub(super) fn docx_box(paras: Vec<docx_rs::Paragraph>, fill: Option<&str>, left: Option<(&str, usize)>) -> docx_rs::Table {
    use docx_rs::*;
    let mut cell = TableCell::new().width(5000, WidthType::Pct).clear_all_border();
    for p in paras {
        cell = cell.add_paragraph(p);
    }
    if let Some(f) = fill {
        cell = cell.shading(Shading::new().shd_type(ShdType::Clear).color("auto").fill(f));
    }
    if let Some((color, size)) = left {
        cell = cell.set_border(TableCellBorder::new(TableCellBorderPosition::Left).color(color).size(size).border_type(BorderType::Single));
    }
    Table::without_borders(vec![TableRow::new(vec![cell])]).width(5000, WidthType::Pct).margins(TableCellMargins::new().margin(110, 160, 110, 200))
}

/// A small, tracked-out uppercase label: table headers, eyebrows, the
/// labels of numbers.
pub(super) fn docx_label(text: &str, color: &str) -> docx_rs::Paragraph {
    use docx_rs::*;
    Paragraph::new().add_run(Run::new().add_text(dd::plain(text).to_uppercase()).size(14).bold().color(color).character_spacing(24))
}

pub(super) fn docx_spacer() -> docx_rs::Paragraph {
    docx_rs::Paragraph::new().line_spacing(docx_rs::LineSpacing::new().before(0).after(80))
}

pub(super) fn docx_picture(bytes: &[u8], w_px: u32, h_px: u32, width_mm: f32) -> docx_rs::Paragraph {
    use docx_rs::*;
    let w_emu = (width_mm * EMU_MM as f32) as u32;
    let h_emu = (w_emu as f64 * h_px as f64 / w_px.max(1) as f64) as u32;
    let pic = Pic::new_with_dimensions(bytes.to_vec(), w_px, h_px).size(w_emu, h_emu);
    Paragraph::new().align(AlignmentType::Center).add_run(Run::new().add_image(pic))
}

/// webp isn't understood by Word or PowerPoint: those become PNG.
pub(super) fn office_image(img: &Image) -> Result<(Vec<u8>, &'static str), String> {
    match img.mime {
        "image/png" => Ok((img.bytes.clone(), "png")),
        "image/jpeg" => Ok((img.bytes.clone(), "jpeg")),
        "image/gif" => Ok((img.bytes.clone(), "gif")),
        _ => {
            let decoded = image::load_from_memory(&img.bytes).map_err(|e| format!("couldn't convert {}: {e}", img.path.display()))?;
            let mut out = Vec::new();
            decoded.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
            Ok((out, "png"))
        }
    }
}

pub(super) fn build_docx(path: &Path, meta: &DocMeta, blocks: &[Block], theme: &Theme, notes: &mut Vec<String>) -> Result<(), String> {
    use docx_rs::*;

    let (page_w, page_h) = dd::page_mm(meta);
    let text_w_mm = page_w - 38.0;
    let fonts = |f: &str| RunFonts::new().ascii(f).hi_ansi(f).cs(f).east_asia(f);
    let heading = |id: &str, name: &str, size: usize, color: &str, level: usize, before: u32, after: u32| {
        Style::new(id, StyleType::Paragraph)
            .name(name)
            .based_on("Normal")
            .next("Normal")
            .q_format(true)
            .size(size)
            .bold()
            .color(color)
            .fonts(fonts(&theme.heading_font))
            .outline_lvl(level)
            .line_spacing(LineSpacing::new().before(before).after(after))
    };

    let mut docx = Docx::new()
        .page_size((page_w * TWIP_MM) as u32, (page_h * TWIP_MM) as u32)
        .page_margin(PageMargin { top: 1134, left: 1077, bottom: 1247, right: 1077, header: 567, footer: 567, gutter: 0 })
        .default_fonts(fonts(&theme.body_font))
        .default_size(21)
        .add_style(Style::new("Normal", StyleType::Paragraph).name("Normal").color(theme.ink.clone()).line_spacing(LineSpacing::new().line(276).after(120)))
        .add_style(heading("Title", "Title", 52, &theme.ink, 0, 0, 60))
        .add_style(Style::new("Subtitle", StyleType::Paragraph).name("Subtitle").based_on("Normal").size(28).color(theme.muted.clone()))
        .add_style(heading("Heading1", "heading 1", 29, &theme.ink, 0, 400, 120))
        .add_style(heading("Heading2", "heading 2", 26, &theme.ink, 1, 240, 80))
        .add_style(heading("Heading3", "heading 3", 15, &theme.muted, 2, 240, 80))
        .add_style(Style::new("Caption", StyleType::Paragraph).name("caption").based_on("Normal").size(15).color(theme.muted.clone()));

    // Lists: one bullet definition; each numbered list gets its own instance
    // so it starts again at 1.
    let level = |l: usize, fmt: &str, text: &str| {
        Level::new(l, Start::new(1), NumberFormat::new(fmt), LevelText::new(text), LevelJc::new("left"))
            .indent(Some(360 * (l as i32 + 1)), Some(SpecialIndentType::Hanging(300)), None, None)
    };
    docx = docx
        .add_abstract_numbering(AbstractNumbering::new(1).add_level(level(0, "bullet", "•")).add_level(level(1, "bullet", "◦")).add_level(level(2, "bullet", "▪")))
        .add_abstract_numbering(AbstractNumbering::new(2).add_level(level(0, "decimal", "%1.")).add_level(level(1, "lowerLetter", "%2.")).add_level(level(2, "lowerRoman", "%3.")))
        .add_numbering(Numbering::new(1, 1));
    let mut next_num = 2usize;

    // Title block or cover.
    let byline: String = [meta.author.as_str(), meta.date.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join("  ·  ");
    if !meta.title.is_empty() {
        if meta.cover {
            let top = if meta.eyebrow.is_empty() { meta.author.clone() } else { meta.eyebrow.clone() };
            docx = docx.add_paragraph(docx_label(&top, &theme.muted).line_spacing(LineSpacing::new().after(4600)));
        } else if !meta.eyebrow.is_empty() {
            docx = docx.add_paragraph(docx_label(&meta.eyebrow, &theme.accent).line_spacing(LineSpacing::new().after(160)));
        }
        docx = docx.add_paragraph(docx_para(&meta.title, None, None, theme).style("Title"));
        if !meta.subtitle.is_empty() {
            docx = docx.add_paragraph(docx_para(&meta.subtitle, None, None, theme).style("Subtitle"));
        }
        if !byline.is_empty() {
            docx = docx.add_paragraph(Paragraph::new().add_run(Run::new().add_text(byline.clone()).size(18).color(theme.muted.clone())));
        }
        if meta.cover {
            docx = docx.add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page)));
        } else {
            docx = docx.add_table(
                Table::without_borders(vec![TableRow::new(vec![TableCell::new()
                    .add_paragraph(Paragraph::new())
                    .clear_all_border()
                    .set_border(TableCellBorder::new(TableCellBorderPosition::Top).color(theme.line.clone()).size(4).border_type(BorderType::Single))])])
                .width(5000, WidthType::Pct),
            );
        }
    }

    for block in blocks {
        match block {
            Block::Heading { text, level } => {
                docx = docx.add_paragraph(docx_para(text, None, None, theme).style(&format!("Heading{level}")).keep_next(true));
            }
            Block::Paragraph { text } => docx = docx.add_paragraph(docx_para(text, None, None, theme)),
            Block::List { items, ordered } => {
                let num = if *ordered {
                    let id = next_num;
                    next_num += 1;
                    docx = docx.add_numbering(Numbering::new(id, 2).add_override(LevelOverride::new(0).start(1)));
                    id
                } else {
                    1
                };
                for (text, l) in items {
                    docx = docx.add_paragraph(
                        docx_para(text, None, None, theme)
                            .numbering(NumberingId::new(num), IndentLevel::new(*l as usize))
                            .line_spacing(LineSpacing::new().line(264).after(40)),
                    );
                }
                docx = docx.add_paragraph(docx_spacer());
            }
            Block::Table { rows, header, caption, align } => {
                if rows.is_empty() {
                    continue;
                }
                let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                let col_w = (text_w_mm * TWIP_MM) as usize / cols;
                let aligns = dd::column_align(rows, *header, align);
                let table_rows: Vec<TableRow> = rows
                    .iter()
                    .enumerate()
                    .map(|(ri, row)| {
                        let head = *header && ri == 0;
                        TableRow::new(
                            (0..cols)
                                .map(|ci| {
                                    let cell_text = row.get(ci).map(String::as_str).unwrap_or("");
                                    let mut p = if head { docx_label(cell_text, &theme.muted) } else { docx_para(cell_text, Some(18), None, theme) }.line_spacing(LineSpacing::new().after(0));
                                    p = match aligns.get(ci).copied() {
                                        Some("right") => p.align(AlignmentType::Right),
                                        Some("center") => p.align(AlignmentType::Center),
                                        _ => p,
                                    };
                                    let (size, color) = if head { (10, theme.ink.clone()) } else { (4, theme.line.clone()) };
                                    TableCell::new()
                                        .add_paragraph(p)
                                        .width(col_w, WidthType::Dxa)
                                        .vertical_align(if head { VAlignType::Bottom } else { VAlignType::Top })
                                        .clear_all_border()
                                        .set_border(TableCellBorder::new(TableCellBorderPosition::Bottom).color(color).size(size).border_type(BorderType::Single))
                                })
                                .collect(),
                        )
                    })
                    .collect();
                docx = docx.add_table(Table::without_borders(table_rows).width(5000, WidthType::Pct).set_grid(vec![col_w; cols]).margins(TableCellMargins::new().margin(90, 120, 90, 120)));
                if !caption.is_empty() {
                    docx = docx.add_paragraph(docx_para(caption, None, None, theme).style("Caption"));
                } else {
                    docx = docx.add_paragraph(docx_spacer());
                }
            }
            Block::Image { image, caption, width_pct } => {
                let (bytes, _) = office_image(image)?;
                docx = docx.add_paragraph(docx_picture(&bytes, image.width, image.height, text_w_mm * *width_pct as f32 / 100.0));
                if !caption.is_empty() {
                    docx = docx.add_paragraph(docx_para(caption, None, None, theme).style("Caption"));
                }
            }
            Block::Quote { text, by } => {
                let serif = RunFonts::new().ascii("Georgia").hi_ansi("Georgia").cs("Georgia");
                let q = |t: &str, c: &str| Run::new().add_text(t).size(30).italic().color(c).fonts(serif.clone());
                let p = Paragraph::new()
                    .line_spacing(LineSpacing::new().before(240).after(100).line(300))
                    .add_run(q("“", &theme.accent))
                    .add_run(q(&dd::plain(text), &theme.ink))
                    .add_run(q("”", &theme.accent));
                docx = docx.add_paragraph(p);
                if !by.is_empty() {
                    docx = docx.add_paragraph(docx_label(by, &theme.muted).line_spacing(LineSpacing::new().after(280)));
                }
            }
            Block::Callout { tone, title, text } => {
                let mut paras = Vec::new();
                if !title.is_empty() {
                    paras.push(docx_label(title, dd::tone_color(tone)).line_spacing(LineSpacing::new().after(60)));
                }
                paras.push(docx_para(text, None, None, theme).line_spacing(LineSpacing::new().after(0)));
                docx = docx.add_table(docx_box(paras, Some(&theme.surface), None)).add_paragraph(docx_spacer());
            }
            Block::Code { text, .. } => {
                let paras = text
                    .lines()
                    .map(|l| {
                        Paragraph::new()
                            .line_spacing(LineSpacing::new().line(240).after(0))
                            .add_run(Run::new().add_text(l).size(18).fonts(RunFonts::new().ascii("Consolas").hi_ansi("Consolas").cs("Consolas")))
                    })
                    .collect();
                docx = docx.add_table(docx_box(paras, Some(&theme.surface), None)).add_paragraph(docx_spacer());
            }
            Block::Metrics { items } => {
                if items.is_empty() {
                    continue;
                }
                let cells: Vec<TableCell> = items
                    .iter()
                    .enumerate()
                    .map(|(k, m)| {
                        let mut c = TableCell::new()
                            .clear_all_border()
                            .set_border(TableCellBorder::new(TableCellBorderPosition::Top).color(theme.ink.clone()).size(10).border_type(BorderType::Single))
                            .add_paragraph(docx_label(&m.label, &theme.muted).line_spacing(LineSpacing::new().before(60).after(60)))
                            .add_paragraph(docx_para(&m.value, Some(42), Some(&theme.ink), theme).line_spacing(LineSpacing::new().after(20)));
                        if k > 0 {
                            c = c.set_border(TableCellBorder::new(TableCellBorderPosition::Left).color(theme.line.clone()).size(4).border_type(BorderType::Single));
                        }
                        if !m.note.is_empty() {
                            c = c.add_paragraph(docx_para(&m.note, Some(16), Some(&theme.muted), theme));
                        }
                        c
                    })
                    .collect();
                docx = docx
                    .add_table(Table::without_borders(vec![TableRow::new(cells)]).width(5000, WidthType::Pct).margins(TableCellMargins::new().margin(60, 200, 60, 200)))
                    .add_paragraph(docx_spacer());
            }
            Block::Chart { chart } => {
                if !chart.title.is_empty() {
                    docx = docx.add_paragraph(docx_para(&chart.title, Some(19), None, theme).bold().keep_next(true));
                }
                match dd::chart_png(chart, theme, 640, 260) {
                    Ok(png) => docx = docx.add_paragraph(docx_picture(&png, 1280, 520, text_w_mm)),
                    Err(e) => {
                        notes.push(format!("chart \"{}\" is a table because {e}", chart.title));
                        docx = docx.add_table(chart_as_table(chart));
                    }
                }
            }
            Block::Divider => {
                docx = docx.add_table(
                    Table::without_borders(vec![TableRow::new(vec![TableCell::new()
                        .add_paragraph(Paragraph::new())
                        .clear_all_border()
                        .set_border(TableCellBorder::new(TableCellBorderPosition::Top).color(theme.line.clone()).size(6).border_type(BorderType::Single))])])
                    .width(5000, WidthType::Pct),
                );
            }
            Block::PageBreak => docx = docx.add_paragraph(Paragraph::new().add_run(Run::new().add_break(BreakType::Page))),
        }
    }

    let footer_text = if meta.footer.is_empty() { meta.title.clone() } else { meta.footer.clone() };
    docx = docx.footer(
        Footer::new().add_paragraph(
            Paragraph::new()
                .align(AlignmentType::Right)
                .add_run(Run::new().add_text(if footer_text.is_empty() { String::new() } else { format!("{}     ", footer_text.to_uppercase()) }).size(13).color(theme.faint.clone()).character_spacing(20))
                .add_page_num(PageNum::new()),
        ),
    );

    let file = std::fs::File::create(path).map_err(|e| format!("couldn't create file: {e}"))?;
    docx.build().pack(file).map_err(|e| format!("docx write failed: {e}"))?;
    Ok(())
}

pub(super) fn chart_as_table(chart: &Chart) -> docx_rs::Table {
    use docx_rs::*;
    let mut rows = vec![TableRow::new(
        std::iter::once(String::new())
            .chain(chart.series.iter().map(|s| s.name.clone()))
            .map(|t| TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(t).bold())))
            .collect(),
    )];
    for (i, l) in chart.labels.iter().enumerate() {
        rows.push(TableRow::new(
            std::iter::once(l.clone())
                .chain(chart.series.iter().map(|s| s.values.get(i).map(|v| v.to_string()).unwrap_or_default()))
                .map(|t| TableCell::new().add_paragraph(Paragraph::new().add_run(Run::new().add_text(t))))
                .collect(),
        ));
    }
    Table::new(rows).width(5000, WidthType::Pct)
}
