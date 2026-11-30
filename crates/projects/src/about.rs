//! What a listing says about a project beyond its name, and how the directory is searched. Written by strangers: it
//! is checked here, stored as typed, and drawn as plain text.

use serde::{Deserialize, Serialize};

use crate::model::{Invalid, Project, has_controls};

pub const MAX_DESCRIPTION: usize = 4_000;
pub const MAX_GUIDANCE: usize = 4_000;
pub const MAX_TAGS: usize = 8;
pub const MAX_TAG: usize = 24;
/// The longest search that is looked for.
pub const MAX_SEARCH: usize = 100;

/// The categories a project may be listed under; empty is "not said".
pub const CATEGORIES: [&str; 9] = [
    "app",
    "library",
    "tool",
    "game",
    "infrastructure",
    "data",
    "ai",
    "docs",
    "other",
];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct About {
    pub description: String,
    /// One of [`CATEGORIES`], or empty.
    pub category: String,
    /// Lower-case words with hyphens.
    pub tags: Vec<String>,
    /// How to contribute.
    pub guidance: String,
}

/// Text as pasted, made what a listing holds: one kind of line end, and spaces for tabs.
#[must_use]
pub fn pasted(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ")
}

impl About {
    /// [`pasted`] over its long texts.
    #[must_use]
    pub fn tidied(mut self) -> Self {
        self.description = pasted(&self.description);
        self.guidance = pasted(&self.guidance);
        self
    }

    /// Checks the text a person typed before it becomes part of a listing.
    pub fn check(&self) -> Result<(), Invalid> {
        let long = |text: &str, max| text.chars().count() > max || has_controls(text);
        if long(&self.description, MAX_DESCRIPTION) {
            return Err(Invalid::Description);
        }
        if long(&self.guidance, MAX_GUIDANCE) {
            return Err(Invalid::Guidance);
        }
        if !self.category.is_empty() && !CATEGORIES.contains(&self.category.as_str()) {
            return Err(Invalid::Category);
        }
        let tag = |t: &String| {
            (1..=MAX_TAG).contains(&t.len())
                && t.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        };
        let repeated = self
            .tags
            .iter()
            .enumerate()
            .any(|(i, t)| self.tags[..i].contains(t));
        if self.tags.len() > MAX_TAGS || repeated || !self.tags.iter().all(tag) {
            return Err(Invalid::Tags);
        }
        Ok(())
    }
}

/// The text a search looks in, lower case. Every store searches exactly this.
#[must_use]
pub fn searchable(project: &Project) -> String {
    let about = &project.about;
    [
        project.slug.as_str(),
        &project.name,
        &project.summary,
        &about.description,
        &about.tags.join(" "),
    ]
    .join("\n")
    .to_lowercase()
}

/// What the directory is narrowed by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    /// Lower case; empty looks at everything.
    text: String,
    /// Empty is any category.
    category: String,
}

impl Filter {
    #[must_use]
    pub fn new(text: &str, category: &str) -> Self {
        Self {
            text: text
                .trim()
                .chars()
                .take(MAX_SEARCH)
                .collect::<String>()
                .to_lowercase(),
            category: category.trim().to_owned(),
        }
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn category(&self) -> &str {
        &self.category
    }

    #[must_use]
    pub fn matches(&self, project: &Project) -> bool {
        (self.category.is_empty() || project.about.category == self.category)
            && (self.text.is_empty() || searchable(project).contains(&self.text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_text_with_windows_line_ends_and_tabs_is_accepted() {
        let about = About {
            description: "a\r\n\tb\rc".into(),
            ..About::default()
        };
        assert!(about.check().is_err());
        let tidy = about.tidied();
        assert_eq!(tidy.description, "a\n    b\nc");
        assert_eq!(tidy.check(), Ok(()));
    }

    #[test]
    fn hostile_or_oversized_listing_text_is_refused() {
        let ok = About {
            description: "line one\nline two".into(),
            category: "tool".into(),
            tags: vec!["rust".into(), "cli-2".into()],
            guidance: String::new(),
        };
        assert_eq!(ok.check(), Ok(()));
        let with = |change: fn(&mut About)| {
            let mut about = ok.clone();
            change(&mut about);
            about.check()
        };
        assert_eq!(
            with(|a| a.description = "\u{1b}[2J".into()),
            Err(Invalid::Description)
        );
        assert_eq!(
            with(|a| a.guidance = "x".repeat(MAX_GUIDANCE + 1)),
            Err(Invalid::Guidance)
        );
        assert_eq!(
            with(|a| a.category = "malware".into()),
            Err(Invalid::Category)
        );
        assert_eq!(with(|a| a.tags = vec!["Rust".into()]), Err(Invalid::Tags));
        assert_eq!(
            with(|a| a.tags = vec!["a".into(), "a".into()]),
            Err(Invalid::Tags)
        );
        assert_eq!(
            with(|a| a.tags = (0..9).map(|i| i.to_string()).collect()),
            Err(Invalid::Tags)
        );
    }
}
