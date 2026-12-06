//! A ```` ```chart ```` block: one series of numbers the model writes, drawn as a bar, line or pie chart. Any model can
//! write one; a block that is not a chart this app can draw stays shown as the code it is.

use crate::saved::appearance::Visuals;
use serde::{Deserialize, Serialize};

/// The most points a chart draws; more would crowd the labels past reading.
pub const MOST_POINTS: usize = 40;
const TITLE_CHARS: usize = 120;
const LABEL_CHARS: usize = 60;
const UNIT_CHARS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Bar,
    Line,
    Pie,
}

/// A chart as the model wrote it, checked and made plain text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Chart {
    pub kind: Kind,
    pub title: String,
    pub labels: Vec<String>,
    pub values: Vec<f64>,
    pub unit: String,
}

#[derive(Debug, Deserialize)]
struct Raw {
    kind: Kind,
    title: String,
    labels: Vec<String>,
    values: Vec<f64>,
    #[serde(default)]
    unit: String,
}

/// Reads a chart block. Anything this app cannot draw honestly is `None`: a count that does not match, too many points,
/// a number that is not finite, a pie with a negative slice or nothing to show.
#[must_use]
pub fn parse(json: &str) -> Option<Chart> {
    let raw: Raw = serde_json::from_str(json).ok()?;
    let count = raw.labels.len();
    if count == 0
        || count > MOST_POINTS
        || raw.values.len() != count
        || raw.values.iter().any(|v| !v.is_finite())
    {
        return None;
    }
    if raw.kind == Kind::Pie
        && (raw.values.iter().any(|v| *v < 0.0) || raw.values.iter().sum::<f64>() <= 0.0)
    {
        return None;
    }
    Some(Chart {
        kind: raw.kind,
        title: plain(&raw.title, TITLE_CHARS),
        labels: raw
            .labels
            .iter()
            .map(|label| plain(label, LABEL_CHARS))
            .collect(),
        values: raw.values,
        unit: plain(&raw.unit, UNIT_CHARS),
    })
}

/// Model text as plain words: control and invisible formatting characters go, and it is cut to `most` characters.
fn plain(text: &str, most: usize) -> String {
    text.chars()
        .filter(|c| !c.is_control() && !is_invisible(*c))
        .take(most)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// Characters that change how text runs without showing anything: bidirectional overrides, zero-width marks, the byte
/// order mark.
fn is_invisible(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

/// A value as it is written beside its bar: two decimals at most, no trailing zeros.
#[must_use]
pub fn value_text(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// What the model is told about charts, for the setting chosen. Never adds nothing.
#[must_use]
pub fn guide(visuals: Visuals) -> &'static str {
    match visuals {
        Visuals::Never => "",
        Visuals::Helps => {
            "\n\nA ```chart block {\"kind\":\"bar\"|\"line\"|\"pie\",\"title\",\"labels\":[],\"values\":[],\"unit\"} draws a chart: one series, equal-length labels and numbers. Use one only when a chart explains the numbers better than prose."
        }
        Visuals::Always => {
            "\n\nA ```chart block {\"kind\":\"bar\"|\"line\"|\"pie\",\"title\",\"labels\":[],\"values\":[],\"unit\"} draws a chart: one series, equal-length labels and numbers. Include one whenever the reply compares numbers."
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_well_formed_chart_is_read_in_full() {
        let chart = parse(
            r#"{"kind":"bar","title":"Sales","labels":["Jan","Feb"],"values":[3,4.5],"unit":"k"}"#,
        )
        .expect("a chart");
        assert_eq!(chart.kind, Kind::Bar);
        assert_eq!(chart.title, "Sales");
        assert_eq!(chart.labels, ["Jan", "Feb"]);
        assert_eq!(chart.values, [3.0, 4.5]);
        assert_eq!(chart.unit, "k");
    }

    #[test]
    fn every_kind_is_read_and_the_unit_is_optional() {
        for kind in ["bar", "line", "pie"] {
            let json = format!(r#"{{"kind":"{kind}","title":"t","labels":["a"],"values":[1]}}"#);
            assert_eq!(parse(&json).map(|c| c.unit), Some(String::new()), "{kind}");
        }
    }

    #[test]
    fn forty_points_are_the_most_and_a_pie_slice_may_be_zero() {
        let labels: Vec<String> = (0..MOST_POINTS).map(|n| format!("\"p{n}\"")).collect();
        let values: Vec<String> = (0..MOST_POINTS).map(|n| n.to_string()).collect();
        let forty = format!(
            r#"{{"kind":"bar","title":"t","labels":[{}],"values":[{}]}}"#,
            labels.join(","),
            values.join(",")
        );
        assert_eq!(parse(&forty).map(|c| c.values.len()), Some(MOST_POINTS));
        assert!(parse(r#"{"kind":"pie","title":"t","labels":["a","b"],"values":[0,5]}"#).is_some());
    }

    #[test]
    fn what_cannot_be_drawn_is_refused_whole() {
        let labels: Vec<String> = (0..=MOST_POINTS).map(|n| format!("\"p{n}\"")).collect();
        let values: Vec<String> = (0..=MOST_POINTS).map(|n| n.to_string()).collect();
        let too_many = format!(
            r#"{{"kind":"bar","title":"t","labels":[{}],"values":[{}]}}"#,
            labels.join(","),
            values.join(",")
        );
        let cases = [
            r#"{"kind":"bar","title":"t","labels":[],"values":[]}"#,
            too_many.as_str(),
            r#"{"kind":"bar","title":"t","labels":["a","b"],"values":[1]}"#,
            r#"{"kind":"donut","title":"t","labels":["a"],"values":[1]}"#,
            r#"{"kind":"bar","title":"t","labels":["a"],"values":["1"]}"#,
            r#"{"kind":"bar","title":"t","labels":["a"],"values":[1e400]}"#,
            r#"{"kind":"bar","title":"t","labels":["a"]}"#,
            r#"{"kind":"pie","title":"t","labels":["a","b"],"values":[-1,2]}"#,
            r#"{"kind":"pie","title":"t","labels":["a","b"],"values":[0,0]}"#,
            r#"{"kind":"bar","title":"t","labels":["a"],"values":[1]"#,
            "{oops",
            "",
        ];
        for json in cases {
            assert_eq!(parse(json), None, "{json}");
        }
    }

    #[test]
    fn model_text_is_made_plain_and_cut_to_a_sensible_length() {
        let json = format!(
            r#"{{"kind":"bar","title":"A\u0007B\u202ec\n{}","labels":["x\u0000y"],"values":[1],"unit":"{}"}}"#,
            "t".repeat(300),
            "u".repeat(50)
        );
        let chart = parse(&json).expect("a chart");
        assert_eq!(chart.title.chars().count(), TITLE_CHARS);
        assert!(chart.title.starts_with("ABct"), "{}", chart.title);
        assert!(
            !chart
                .title
                .chars()
                .any(|c| c.is_control() || is_invisible(c))
        );
        assert_eq!(chart.labels, ["xy"]);
        assert_eq!(chart.unit.chars().count(), UNIT_CHARS);
    }

    #[test]
    fn values_read_without_trailing_zeros() {
        assert_eq!(value_text(12.0), "12");
        assert_eq!(value_text(4.5), "4.5");
        assert_eq!(value_text(1234.567), "1234.57");
        assert_eq!(value_text(-3.0), "-3");
    }

    #[test]
    fn the_guide_follows_the_setting_and_stays_within_budget() {
        assert_eq!(guide(Visuals::Never), "");
        for visuals in [Visuals::Helps, Visuals::Always] {
            let text = guide(visuals);
            assert!(
                text.len() / 4 <= 90,
                "{visuals:?} about {} tokens",
                text.len() / 4
            );
            assert!(text.contains("```chart"), "{visuals:?}");
        }
        assert!(guide(Visuals::Helps).contains("better than prose"));
        assert!(guide(Visuals::Always).contains("compares"));
    }
}
