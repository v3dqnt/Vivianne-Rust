//! What `edit` says when its text is not found, or found too often: where the likeliest place is and what is really
//! written there, so the next call can be right without reading the file first.

const MAX_LINES_SCANNED: usize = 50_000;
const MAX_SHOWN: usize = 6;
const MAX_LINE_CHARS: usize = 160;
/// How many places are named when the text matches more than once.
pub(super) const MAX_PLACES: usize = 6;

fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn shown(lines: &[&str], from: usize, count: usize) -> String {
    let mut out = String::new();
    for (i, line) in lines
        .iter()
        .enumerate()
        .skip(from)
        .take(count.min(MAX_SHOWN))
    {
        let cut: String = line.chars().take(MAX_LINE_CHARS).collect();
        out.push_str(&format!("\n{:>5}| {cut}", i + 1));
    }
    out
}

/// The lines (1-based) where `old` starts, at most [`MAX_PLACES`] of them.
pub(super) fn places(text: &str, old: &str) -> Vec<usize> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find(old) {
        let abs = from + at;
        found.push(text[..abs].matches('\n').count() + 1);
        if found.len() == MAX_PLACES {
            break;
        }
        from = abs + old.len().max(1);
    }
    found
}

/// A hint to add after "not found": the place whose text is the same but for spacing, else the line most like the
/// first line of `old`; empty when nothing is close.
pub(super) fn hint(text: &str, old: &str) -> String {
    let lines: Vec<&str> = text.lines().take(MAX_LINES_SCANNED).collect();
    let wanted: Vec<&str> = old.lines().collect();
    let height = wanted.len().max(1);
    let flat = squash(old);
    if !flat.is_empty() {
        for start in 0..lines.len().saturating_sub(height - 1) {
            if squash(&lines[start..start + height].join("\n")) == flat {
                return format!(
                    ". The same text is at line {} with different spacing (indentation, tabs or line endings); it is written:{}",
                    start + 1,
                    shown(&lines, start, height)
                );
            }
        }
    }
    let Some(first) = wanted.iter().map(|l| l.trim()).find(|l| !l.is_empty()) else {
        return String::new();
    };
    let tokens: Vec<&str> = first.split_whitespace().collect();
    let mut best: Option<(usize, usize)> = None;
    for (i, line) in lines.iter().enumerate() {
        let theirs: Vec<&str> = line.split_whitespace().collect();
        let same = tokens.iter().filter(|t| theirs.contains(t)).count();
        if same * 10 >= tokens.len().max(theirs.len()) * 6
            && same >= 2
            && best.is_none_or(|(_, s)| same > s)
        {
            best = Some((i, same));
        }
    }
    best.map_or_else(String::new, |(i, _)| {
        format!(
            ". The closest line is {}; it is written:{}",
            i + 1,
            shown(&lines, i, height)
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str =
        "fn a() {\n    let x = 1;\n    let y = 2;\n}\n\nfn b() {\n    let x = 1;\n}\n";

    #[test]
    fn the_same_text_with_other_spacing_is_pointed_out_with_its_real_form() {
        let h = hint(FILE, "let x = 1;\nlet y = 2;");
        assert!(h.contains("line 2 with different spacing"), "{h}");
        assert!(
            h.contains("    2|     let x = 1;") && h.contains("    3|     let y = 2;"),
            "{h}"
        );
    }

    #[test]
    fn a_near_line_is_offered_and_a_far_one_is_not() {
        let h = hint(FILE, "fn b() -> u32 {");
        assert!(h.contains("closest line is 6"), "{h}");
        assert_eq!(hint(FILE, "completely different words entirely"), "");
        assert_eq!(hint(FILE, "   \n"), "");
    }

    #[test]
    fn repeated_text_lists_where() {
        assert_eq!(places(FILE, "let x = 1;"), vec![2, 7]);
        assert_eq!(places("a\na\na\na\na\na\na\na", "a").len(), MAX_PLACES);
    }
}
