//! Part of `doc_design.rs`.

use super::*;

// ── Charts (SVG) ─────────────────────────────────────────────────────────
//
// Quiet: hairline gridlines, no axis boxes, labels in the muted colour, the
// accent on the lead series and neutrals for comparisons; lines labelled at
// their ends instead of a legend where that reads better.

/// A round step for an axis covering `0..=max`, about five ticks.
pub(super) fn nice_step(max: f64) -> f64 {
    if max <= 0.0 {
        return 1.0;
    }
    let raw = max / 5.0;
    let mag = 10f64.powf(raw.log10().floor());
    let n = raw / mag;
    mag * if n <= 1.0 { 1.0 } else if n <= 2.0 { 2.0 } else if n <= 2.5 { 2.5 } else if n <= 5.0 { 5.0 } else { 10.0 }
}

pub(super) fn short_num(v: f64, unit: &str) -> String {
    let a = v.abs();
    let s = if a >= 1e9 {
        format!("{:.1}B", v / 1e9)
    } else if a >= 1e6 {
        format!("{:.1}M", v / 1e6)
    } else if a >= 1e4 {
        format!("{:.0}k", v / 1e3)
    } else if v.fract() == 0.0 {
        group_thousands(v)
    } else {
        format!("{v:.1}")
    };
    let s = s.replace(".0B", "B").replace(".0M", "M");
    match unit {
        "" => s,
        "%" => format!("{s}%"),
        u if u.len() <= 2 && !u.chars().any(|c| c.is_alphabetic()) => format!("{u}{s}"),
        u => format!("{s} {u}"),
    }
}

pub fn chart_svg(c: &Chart, theme: &Theme, w: u32, h: u32) -> String {
    let pal = theme.palette();
    let (w, h) = (w as f64, h as f64);
    let muted = &theme.muted;
    let grid = &theme.line;
    let font = format!("font-family:{};font-size:11.5px;fill:#{muted};font-variant-numeric:tabular-nums", theme.body_css.replace('"', "'"));
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" style=\"{font}\">");
    let ink = &theme.ink;

    if matches!(c.kind.as_str(), "pie" | "donut") {
        let values = &c.series[0].values;
        let total: f64 = values.iter().map(|v| v.max(0.0)).sum::<f64>().max(1e-9);
        let (cx, cy, r) = (h / 2.0, h / 2.0, h / 2.0 - 8.0);
        // Shades of the accent, darkest first, then neutrals.
        let shades: Vec<String> = (0..values.len())
            .map(|i| if i < 4 { mix(&theme.accent, &theme.paper, i as f32 * 0.22) } else { mix(&theme.ink, &theme.paper, 0.35 + (i - 4) as f32 * 0.15) })
            .collect();
        let mut a0 = -std::f64::consts::FRAC_PI_2;
        for (i, v) in values.iter().enumerate() {
            let frac = v.max(0.0) / total;
            let a1 = a0 + frac * std::f64::consts::TAU;
            let large = if frac > 0.5 { 1 } else { 0 };
            let (x0, y0, x1, y1) = (cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin());
            if frac >= 0.9999 {
                s.push_str(&format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" fill=\"#{}\"/>", shades[i]));
            } else {
                s.push_str(&format!(
                    "<path d=\"M{cx},{cy} L{x0:.1},{y0:.1} A{r},{r} 0 {large} 1 {x1:.1},{y1:.1} Z\" fill=\"#{}\" stroke=\"#{}\" stroke-width=\"2\"/>",
                    shades[i], theme.paper
                ));
            }
            a0 = a1;
        }
        if c.kind == "donut" {
            s.push_str(&format!("<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{:.1}\" fill=\"#{}\"/>", r * 0.62, theme.paper));
        }
        let lx = cx + r + 40.0;
        let rows = c.labels.len().max(1) as f64;
        let y0 = cy - (rows - 1.0) * 13.0;
        for (i, (label, v)) in c.labels.iter().zip(values).enumerate() {
            let y = y0 + i as f64 * 26.0;
            s.push_str(&format!(
                "<circle cx=\"{lx}\" cy=\"{:.1}\" r=\"4.5\" fill=\"#{}\"/><text x=\"{}\" y=\"{:.1}\" style=\"fill:#{ink}\">{}</text><text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\" style=\"font-weight:600;fill:#{ink}\">{:.0}%</text>",
                y - 4.0,
                shades[i],
                lx + 14.0,
                y,
                esc(label),
                w - 8.0,
                y,
                v.max(0.0) / total * 100.0
            ));
        }
        s.push_str("</svg>");
        return s;
    }

    let max = c.series.iter().flat_map(|s| s.values.iter().copied()).fold(0.0f64, f64::max);
    let step = nice_step(max);
    let top = (max / step).ceil().max(1.0) * step;
    let multi = c.series.len() > 1;
    let line_like = matches!(c.kind.as_str(), "line" | "area");
    // Lines are labelled at their ends; bars get a small legend.
    let legend = multi && !line_like;
    let end_labels = multi && line_like;
    let label_w = if end_labels { c.series.iter().map(|s| s.name.chars().count()).max().unwrap_or(0) as f64 * 7.0 + 14.0 } else { 0.0 };
    let n = c.labels.len().max(1) as f64;

    if c.kind == "hbar" {
        let left = c.labels.iter().map(|l| l.chars().count()).max().unwrap_or(4) as f64 * 6.6 + 14.0;
        let (tp, right) = (if legend { 26.0 } else { 4.0 }, 60.0);
        let pw = w - left - right;
        let ph = h - tp - 4.0;
        if legend {
            legend_svg(&mut s, c, &pal, 0.0);
        }
        let band = ph / n;
        let k = c.series.len() as f64;
        let bar = (band * 0.62 / k).min(22.0);
        for (li, label) in c.labels.iter().enumerate() {
            let y0 = tp + band * li as f64 + (band - bar * k) / 2.0;
            s.push_str(&format!("<text x=\"0\" y=\"{:.1}\" style=\"fill:#{ink}\">{}</text>", y0 + bar * k / 2.0 + 4.0, esc(label)));
            for (si, se) in c.series.iter().enumerate() {
                let v = se.values.get(li).copied().unwrap_or(0.0).max(0.0);
                let bw = pw * v / top;
                s.push_str(&format!("<rect x=\"{left}\" y=\"{:.1}\" width=\"{bw:.1}\" height=\"{:.1}\" fill=\"#{}\"/>", y0 + bar * si as f64, bar - 2.0, pal[si % pal.len()]));
                if !multi {
                    s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" style=\"fill:#{ink};font-weight:600\">{}</text>", left + bw + 6.0, y0 + bar / 2.0 + 4.0, short_num(v, &c.unit)));
                }
            }
        }
        s.push_str(&format!("<line x1=\"{left}\" y1=\"{tp}\" x2=\"{left}\" y2=\"{}\" stroke=\"#{}\"/>", tp + ph, theme.faint));
        s.push_str("</svg>");
        return s;
    }

    let left = (short_num(top, &c.unit).chars().count() as f64 * 7.0 + 12.0).max(34.0);
    let (tp, bottom, right) = (if legend { 30.0 } else { 10.0 }, 26.0, 8.0 + label_w);
    let (pw, ph) = (w - left - right, h - tp - bottom);
    if legend {
        legend_svg(&mut s, c, &pal, left);
    }
    // Gridlines and value labels.
    let ticks = (top / step).round() as i32;
    for k in 0..=ticks {
        let v = k as f64 * step;
        let y = tp + ph - ph * v / top;
        if k > 0 {
            s.push_str(&format!("<line x1=\"{left}\" y1=\"{y:.1}\" x2=\"{}\" y2=\"{y:.1}\" stroke=\"#{grid}\" stroke-width=\"1\"/>", left + pw));
        }
        s.push_str(&format!("<text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>", left - 10.0, y + 4.0, short_num(v, &c.unit)));
    }
    let band = pw / n;
    let every = ((n * 54.0 / pw).ceil() as usize).max(1);
    for (li, label) in c.labels.iter().enumerate() {
        if li % every == 0 {
            let x = left + band * (li as f64 + 0.5);
            s.push_str(&format!("<text x=\"{x:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>", tp + ph + 19.0, esc(label)));
        }
    }
    if c.kind == "bar" {
        let k = c.series.len() as f64;
        let bar = (band * 0.62 / k).min(56.0);
        for li in 0..c.labels.len() {
            let x0 = left + band * li as f64 + (band - bar * k) / 2.0;
            for (si, se) in c.series.iter().enumerate() {
                let v = se.values.get(li).copied().unwrap_or(0.0).max(0.0);
                let bh = ph * v / top;
                s.push_str(&format!(
                    "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{bh:.1}\" fill=\"#{}\"/>",
                    x0 + bar * si as f64 + 1.0,
                    tp + ph - bh,
                    (bar - 2.0).max(2.0),
                    pal[si % pal.len()]
                ));
                if !multi && n <= 14.0 {
                    s.push_str(&format!(
                        "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"fill:#{ink};font-weight:600\">{}</text>",
                        x0 + bar / 2.0,
                        tp + ph - bh - 7.0,
                        short_num(v, &c.unit)
                    ));
                }
            }
        }
    } else {
        // Draw comparisons first so the lead series sits on top.
        for (si, se) in c.series.iter().enumerate().rev() {
            let col = &pal[si % pal.len()];
            let pts: Vec<(f64, f64)> = se.values.iter().enumerate().map(|(i, v)| (left + band * (i as f64 + 0.5), tp + ph - ph * v.max(0.0) / top)).collect();
            let path: String = pts.iter().enumerate().map(|(i, (x, y))| format!("{}{x:.1},{y:.1}", if i == 0 { "M" } else { " L" })).collect();
            if c.kind == "area" && si == 0 {
                if let (Some(first), Some(last)) = (pts.first(), pts.last()) {
                    s.push_str(&format!("<path d=\"{path} L{:.1},{} L{:.1},{} Z\" fill=\"#{col}\" fill-opacity=\"0.12\"/>", last.0, tp + ph, first.0, tp + ph));
                }
            }
            let width = if si == 0 { 2.4 } else { 1.8 };
            s.push_str(&format!("<path d=\"{path}\" fill=\"none\" stroke=\"#{col}\" stroke-width=\"{width}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>"));
            if let Some((x, y)) = pts.last() {
                s.push_str(&format!("<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"3.2\" fill=\"#{col}\"/>"));
                if end_labels {
                    s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" style=\"fill:#{col};font-weight:600\">{}</text>", x + 9.0, y + 4.0, esc(&se.name)));
                } else if !multi {
                    s.push_str(&format!("<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\" style=\"fill:#{ink};font-weight:600\">{}</text>", x, y - 10.0, short_num(se.values.last().copied().unwrap_or(0.0), &c.unit)));
                }
            }
        }
    }
    s.push_str(&format!("<line x1=\"{left}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"#{}\" stroke-width=\"1\"/>", tp + ph, left + pw, tp + ph, theme.faint));
    s.push_str("</svg>");
    s
}

pub(super) fn legend_svg(s: &mut String, c: &Chart, pal: &[String], x0: f64) {
    let mut x = x0;
    for (i, se) in c.series.iter().enumerate() {
        s.push_str(&format!("<rect x=\"{x}\" y=\"5\" width=\"9\" height=\"9\" fill=\"#{}\"/><text x=\"{}\" y=\"13.5\">{}</text>", pal[i % pal.len()], x + 14.0, esc(&se.name)));
        x += 30.0 + se.name.chars().count() as f64 * 6.8;
    }
}
