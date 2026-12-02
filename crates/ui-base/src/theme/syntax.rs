//! The colours of code: the editor, the diffs and code blocks. A soft set of hues, so what a word is can be told
//! at a glance: keywords mauve, functions blue, types yellow, strings green, numbers peach, comments grey.
//! `DESIGN.md` lets syntax keep its own colours.

use std::sync::Arc;

use gpui_kit::component::highlighter::HighlightTheme;

const DARK: &str = r##"{
  "name": "Vivianne Dark",
  "appearance": "dark",
  "style": {
    "editor.foreground": "#cdd6f4",
    "editor.line_number": "#6c7086",
    "editor.active_line_number": "#b4befe",
    "syntax": {
      "attribute": { "color": "#f9e2af" },
      "boolean": { "color": "#fab387" },
      "comment": { "color": "#7f849c", "font_style": "italic" },
      "comment_doc": { "color": "#7f849c", "font_style": "italic" },
      "constant": { "color": "#fab387" },
      "constructor": { "color": "#f9e2af" },
      "enum": { "color": "#f9e2af" },
      "function": { "color": "#89b4fa" },
      "keyword": { "color": "#cba6f7" },
      "label": { "color": "#74c7ec" },
      "number": { "color": "#fab387" },
      "operator": { "color": "#89dceb" },
      "preproc": { "color": "#f5c2e7" },
      "property": { "color": "#b4befe" },
      "punctuation": { "color": "#9399b2" },
      "punctuation.bracket": { "color": "#9399b2" },
      "punctuation.delimiter": { "color": "#9399b2" },
      "punctuation.special": { "color": "#f5c2e7" },
      "string": { "color": "#a6e3a1" },
      "string.escape": { "color": "#f5c2e7" },
      "string.regex": { "color": "#f5c2e7" },
      "string.special": { "color": "#f5c2e7" },
      "tag": { "color": "#cba6f7" },
      "title": { "color": "#89b4fa", "font_weight": 700 },
      "type": { "color": "#f9e2af" },
      "variable": { "color": "#cdd6f4" },
      "variable.special": { "color": "#f38ba8" },
      "variant": { "color": "#94e2d5" }
    }
  }
}"##;

/// The theme for a dark window. A light one keeps the Kit's own.
pub fn dark() -> Option<Arc<HighlightTheme>> {
    serde_json::from_str(DARK).ok().map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_reads_and_colours_a_keyword_apart_from_text() {
        let theme = dark().expect("reads");
        assert_eq!(theme.name, "Vivianne Dark");
        let (keyword, text) = (theme.style("keyword"), theme.style("variable"));
        assert!(keyword.is_some());
        assert_ne!(keyword, text);
    }
}
