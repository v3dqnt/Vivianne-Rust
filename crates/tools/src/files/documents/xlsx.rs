//! Part of `documents.rs`.

use super::*;

// ── XLSX ──────────────────────────────────────────────────────────────────

pub(super) fn col_index(letters: &str) -> Option<u16> {
    let mut n: u32 = 0;
    for c in letters.trim().chars() {
        if !c.is_ascii_alphabetic() {
            return None;
        }
        n = n * 26 + (c.to_ascii_uppercase() as u32 - 'A' as u32 + 1);
    }
    (n > 0 && n <= 16_384).then(|| (n - 1) as u16)
}

/// "F2" → (row 1, col 5).
pub(super) fn cell_ref(s: &str) -> Option<(u32, u16)> {
    let split = s.find(|c: char| c.is_ascii_digit())?;
    let col = col_index(&s[..split])?;
    let row: u32 = s[split..].parse().ok()?;
    (row > 0).then(|| (row - 1, col))
}

pub(super) fn col_letter(mut c: u16) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    s
}

pub(super) fn rgb(hex: &str) -> rust_xlsxwriter::Color {
    rust_xlsxwriter::Color::RGB(u32::from_str_radix(hex, 16).unwrap_or(0))
}

pub(super) fn num_format(kind: &str, currency: &str) -> Option<String> {
    Some(match kind {
        "currency" | "money" => format!("{c}#,##0.00;[Red]-{c}#,##0.00", c = if currency.is_empty() { "$" } else { currency }),
        "percent" | "%" => "0.0%".into(),
        "number" | "decimal" => "#,##0.00".into(),
        "integer" | "int" => "#,##0".into(),
        "date" => "yyyy-mm-dd".into(),
        "datetime" => "yyyy-mm-dd hh:mm".into(),
        _ => return None,
    })
}

pub(super) fn build_xlsx(path: &Path, sheets: &Value, theme: &Theme) -> Result<(), String> {
    use rust_xlsxwriter::*;

    let sheets = sheets.as_array().ok_or("`sheets` must be an array for xlsx")?;
    if sheets.is_empty() {
        return Err("`sheets` was empty — an xlsx needs at least one sheet".to_string());
    }
    let mut workbook = Workbook::new();
    let font = theme.body_font.trim_end_matches(" Semibold").to_string();
    let base = Format::new().set_font_name(&font).set_font_size(10.5);
    let border = rgb(&theme.line);

    for (si, sheet) in sheets.iter().enumerate() {
        let name: String = sheet
            .get("name")
            .and_then(|n| n.as_str())
            .map(|n| n.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect())
            .filter(|n: &String| !n.trim().is_empty())
            .unwrap_or_else(|| format!("Sheet{}", si + 1));
        let worksheet = workbook.add_worksheet();
        worksheet.set_name(&name).map_err(|e| format!("sheet {si} name rejected: {e}"))?;

        let rows = sheet.get("rows").and_then(|r| r.as_array()).ok_or(format!("sheet {si} has no `rows` array"))?;
        let header = sheet.get("header").and_then(|h| h.as_bool()).unwrap_or(true);
        let columns: Vec<&Value> = sheet.get("columns").and_then(|c| c.as_array()).map(|a| a.iter().collect()).unwrap_or_default();
        let currency = sheet.get("currency").and_then(|c| c.as_str()).unwrap_or("");
        let ncols = rows.iter().filter_map(|r| r.as_array()).map(|r| r.len()).max().unwrap_or(0).max(columns.len());
        let col_kind = |c: usize| columns.get(c).and_then(|v| v.get("format")).and_then(|f| f.as_str()).unwrap_or("");

        // A quiet header: bold ink on the page's surface tone over an ink
        // rule; rows divided by hairlines, no banding.
        let header_fmt = base.clone().set_bold().set_font_color(rgb(&theme.ink)).set_background_color(rgb(&theme.surface)).set_border_bottom(FormatBorder::Thin).set_border_bottom_color(rgb(&theme.ink)).set_align(FormatAlign::VerticalCenter);
        let cell_fmt = |c: usize, zebra: bool| {
            let mut f = base.clone().set_border_bottom(FormatBorder::Thin).set_border_bottom_color(border);
            let _ = zebra;
            if let Some(nf) = num_format(col_kind(c), currency) {
                f = f.set_num_format(nf);
            }
            f
        };

        let first_data = if header { 1 } else { 0 };
        for (r, row) in rows.iter().enumerate() {
            let Some(cells) = row.as_array() else { continue };
            let is_header = header && r == 0;
            let zebra = !is_header && (r - first_data) % 2 == 1;
            for (c, cell) in cells.iter().enumerate() {
                let (ri, ci) = (r as u32, c as u16);
                let mut fmt = if is_header { header_fmt.clone() } else { cell_fmt(c, zebra) };
                // `{value|formula, bold?, color?, fill?, format?}` for one-off styling.
                let (value, formula) = match cell {
                    Value::Object(o) => {
                        if o.get("bold").and_then(|b| b.as_bool()) == Some(true) {
                            fmt = fmt.set_bold();
                        }
                        if let Some(c) = o.get("color").and_then(|c| c.as_str()).and_then(dd::hex) {
                            fmt = fmt.set_font_color(rgb(&c));
                        }
                        if let Some(c) = o.get("fill").and_then(|c| c.as_str()).and_then(dd::hex) {
                            fmt = fmt.set_background_color(rgb(&c));
                        }
                        if let Some(nf) = o.get("format").and_then(|f| f.as_str()).and_then(|f| num_format(f, currency)) {
                            fmt = fmt.set_num_format(nf);
                        }
                        (o.get("value").cloned().unwrap_or(Value::Null), o.get("formula").and_then(|f| f.as_str()).map(String::from))
                    }
                    Value::String(s) if s.starts_with('=') && !is_header => (Value::Null, Some(s.clone())),
                    other => (other.clone(), None),
                };
                let res = if let Some(f) = formula {
                    worksheet.write_formula_with_format(ri, ci, Formula::new(f), &fmt).map(|_| ())
                } else {
                    match &value {
                        Value::Number(n) => worksheet.write_number_with_format(ri, ci, n.as_f64().unwrap_or(0.0), &fmt).map(|_| ()),
                        Value::Bool(b) => worksheet.write_boolean_with_format(ri, ci, *b, &fmt).map(|_| ()),
                        Value::Null => worksheet.write_blank(ri, ci, &fmt).map(|_| ()),
                        Value::String(s) if matches!(col_kind(c), "date" | "datetime") && !is_header => match ExcelDateTime::parse_from_str(s) {
                            Ok(d) => worksheet.write_datetime_with_format(ri, ci, &d, &fmt).map(|_| ()),
                            Err(_) => worksheet.write_string_with_format(ri, ci, s, &fmt).map(|_| ()),
                        },
                        other => worksheet.write_string_with_format(ri, ci, dd::cell_text(other), &fmt).map(|_| ()),
                    }
                };
                res.map_err(|e| format!("sheet '{name}' cell {}{}: {e}", col_letter(ci), ri + 1))?;
            }
        }

        let nrows = rows.len() as u32;
        let last_data = nrows.saturating_sub(1);
        // A totals row: `total_row: true` sums every numeric column, or
        // `{"label": "Total", "columns": {"C": "sum", "D": "average"}}`.
        let mut used_rows = nrows;
        if let Some(t) = sheet.get("total_row").filter(|t| !t.is_null() && t.as_bool() != Some(false)) {
            if nrows > first_data as u32 {
                let r = nrows;
                let label = t.get("label").and_then(|l| l.as_str()).unwrap_or("Total");
                let total_fmt = base.clone().set_bold().set_border_top(FormatBorder::Medium).set_border_top_color(rgb(&theme.accent));
                worksheet.write_string_with_format(r, 0, label, &total_fmt).map_err(|e| e.to_string())?;
                for c in 1..ncols as u16 {
                    let func = match t.get("columns").and_then(|m| m.get(col_letter(c))).and_then(|f| f.as_str()) {
                        Some(f) => f.to_uppercase(),
                        None if t.get("columns").is_none() => {
                            let numeric = rows.iter().skip(first_data).filter_map(|r| r.as_array()).filter_map(|r| r.get(c as usize)).any(|v| v.is_number() || v.as_str().is_some_and(|s| s.starts_with('=')));
                            if numeric { "SUM".into() } else { continue }
                        }
                        None => continue,
                    };
                    let func = match func.as_str() {
                        "AVG" | "MEAN" => "AVERAGE".to_string(),
                        f => f.to_string(),
                    };
                    let mut f = total_fmt.clone();
                    if let Some(nf) = num_format(col_kind(c as usize), currency) {
                        f = f.set_num_format(nf);
                    }
                    let l = col_letter(c);
                    worksheet
                        .write_formula_with_format(r, c, Formula::new(format!("={func}({l}{}:{l}{})", first_data + 1, nrows)), &f)
                        .map_err(|e| e.to_string())?;
                }
                used_rows += 1;
            }
        }

        if header && nrows > 0 && ncols > 0 {
            worksheet.set_row_height(0, 22).map_err(|e| e.to_string())?;
            if sheet.get("freeze").and_then(|f| f.as_bool()).unwrap_or(true) {
                worksheet.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
            }
            if sheet.get("filter").and_then(|f| f.as_bool()).unwrap_or(true) && last_data > 0 {
                worksheet.autofilter(0, 0, last_data, (ncols - 1) as u16).map_err(|e| e.to_string())?;
            }
        }
        worksheet.autofit();
        // Autofit can't see what a formula will show, so columns of numbers
        // get room for totals (and never show ####).
        for c in 0..ncols {
            let numeric = rows.iter().skip(first_data).filter_map(|r| r.as_array()).filter_map(|r| r.get(c)).any(|v| v.is_number() || v.as_str().is_some_and(|s| s.starts_with('=')) || v.get("formula").is_some());
            if numeric {
                let header_len = rows.first().and_then(|r| r.get(c)).map(|v| dd::cell_text(v).chars().count()).unwrap_or(0) as f64;
                worksheet.set_column_width(c as u16, (header_len + 4.0).max(14.0)).map_err(|e| e.to_string())?;
            }
        }
        for (c, col) in columns.iter().enumerate() {
            if let Some(w) = col.get("width").and_then(|w| w.as_f64()) {
                worksheet.set_column_width(c as u16, w.clamp(2.0, 120.0)).map_err(|e| e.to_string())?;
            }
        }

        // Native charts, live over the sheet's own data.
        for (k, ch) in sheet.get("charts").and_then(|c| c.as_array()).into_iter().flatten().enumerate() {
            let kind = match ch.get("type").and_then(|t| t.as_str()).unwrap_or("column") {
                "bar" => ChartType::Bar,
                "line" => ChartType::Line,
                "pie" => ChartType::Pie,
                "doughnut" | "donut" => ChartType::Doughnut,
                "area" => ChartType::Area,
                "scatter" => ChartType::Scatter,
                _ => ChartType::Column,
            };
            let cats = ch.get("categories").and_then(|c| c.as_str()).and_then(col_index).ok_or(format!("sheet '{name}' chart {k}: `categories` must be a column letter, e.g. \"A\""))?;
            let values: Vec<u16> = ch.get("values").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).filter_map(col_index).collect()).unwrap_or_default();
            if values.is_empty() {
                return Err(format!("sheet '{name}' chart {k}: `values` must list column letters, e.g. [\"B\", \"C\"]"));
            }
            let (r0, r1) = (first_data as u32, last_data);
            let mut chart = Chart::new(kind);
            let pal = theme.palette();
            for (i, v) in values.iter().enumerate() {
                let series = chart.add_series();
                series.set_categories((name.as_str(), r0, cats, r1, cats)).set_values((name.as_str(), r0, *v, r1, *v));
                if header {
                    series.set_name((name.as_str(), 0, *v));
                }
                if !matches!(kind, ChartType::Pie | ChartType::Doughnut) {
                    let fill = rgb(&pal[i % pal.len()]);
                    series.set_format(ChartFormat::new().set_solid_fill(ChartSolidFill::new().set_color(fill)).set_line(ChartLine::new().set_color(fill).set_width(2.25)));
                }
            }
            if let Some(t) = ch.get("title").and_then(|t| t.as_str()) {
                chart.title().set_name(t);
            }
            chart.legend().set_position(ChartLegendPosition::Bottom);
            if values.len() == 1 && !matches!(kind, ChartType::Pie | ChartType::Doughnut) {
                chart.legend().set_hidden();
            }
            chart.set_width(ch.get("width").and_then(|w| w.as_u64()).unwrap_or(560) as u32);
            chart.set_height(ch.get("height").and_then(|h| h.as_u64()).unwrap_or(300) as u32);
            let (ar, ac) = ch
                .get("anchor")
                .and_then(|a| a.as_str())
                .and_then(cell_ref)
                .unwrap_or((1 + k as u32 * 17, ncols as u16 + 1));
            worksheet.insert_chart(ar, ac, &chart).map_err(|e| format!("sheet '{name}' chart {k}: {e}"))?;
        }
        let _ = used_rows;
    }

    workbook.save(path).map_err(|e| format!("xlsx write failed: {e}"))?;
    Ok(())
}
