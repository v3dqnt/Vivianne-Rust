//! Finding a skill by what it is for, and sorting skills into categories. Both are plain arithmetic over the
//! skills' names and descriptions: no model is called, so a search costs nothing and works the same for any model.
//!
//! A query is cut into words, common words are dropped and endings are trimmed (`testing` and `tests` both reach
//! `test`). A word in a skill's name counts most, a word in its description less, and a rare word more than a
//! common one. A word one letter off a name still counts, because a spoken name is often misheard.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::skills::Skill;

/// Words that say nothing about what a skill is for.
const STOP: &[&str] = &[
    "a", "an", "the", "and", "or", "of", "to", "for", "in", "on", "with", "my", "me", "i", "it",
    "is", "be", "do", "use", "make", "want", "need", "please", "can", "you", "that", "this",
    "some", "skill", "help", "using", "when", "how", "what", "about", "from", "into", "up", "get",
];

/// Categories and the words that point to each. A word in the skill's name counts three times a word in its
/// description. The first category with the most points wins; a skill that scores nowhere is `Other`.
const CATEGORIES: &[(&str, &[&str])] = &[
    (
        "Design & UI",
        &[
            "design",
            "ui",
            "ux",
            "css",
            "layout",
            "typography",
            "color",
            "animation",
            "motion",
            "visual",
            "figma",
            "icon",
            "accessibility",
            "brand",
            "interface",
            "wireframe",
            "theme",
            "font",
        ],
    ),
    (
        "Frontend",
        &[
            "react",
            "vue",
            "angular",
            "svelte",
            "nextjs",
            "frontend",
            "component",
            "tailwind",
            "html",
            "javascript",
            "typescript",
            "browser",
            "web",
            "shadcn",
            "expo",
        ],
    ),
    (
        "Backend & APIs",
        &[
            "api",
            "backend",
            "server",
            "database",
            "sql",
            "postgres",
            "graphql",
            "rest",
            "node",
            "django",
            "fastapi",
            "schema",
            "migration",
            "redis",
            "supabase",
        ],
    ),
    (
        "Testing & QA",
        &[
            "test",
            "tdd",
            "qa",
            "e2e",
            "playwright",
            "unit",
            "coverage",
            "debug",
            "bug",
            "verify",
            "fixture",
        ],
    ),
    (
        "Security",
        &[
            "security",
            "vulnerability",
            "pentest",
            "exploit",
            "owasp",
            "xss",
            "injection",
            "threat",
            "attack",
            "malware",
            "secret",
        ],
    ),
    (
        "Code & Git",
        &[
            "git", "commit", "review", "pr", "refactor", "lint", "clean", "merge", "branch",
            "simplify", "code", "diff",
        ],
    ),
    (
        "Docs & Writing",
        &[
            "doc",
            "readme",
            "writing",
            "copy",
            "prose",
            "changelog",
            "markdown",
            "blog",
            "proofread",
            "article",
            "documentation",
        ],
    ),
    (
        "DevOps & Cloud",
        &[
            "deploy",
            "docker",
            "kubernetes",
            "aws",
            "azure",
            "terraform",
            "ci",
            "cloud",
            "infrastructure",
            "vercel",
            "devops",
            "helm",
            "pipeline",
        ],
    ),
    (
        "Data & ML",
        &[
            "data",
            "ml",
            "machine",
            "model",
            "embedding",
            "dataset",
            "analytics",
            "pandas",
            "statistic",
            "chart",
            "visualization",
            "notebook",
        ],
    ),
    (
        "AI & Agents",
        &[
            "agent",
            "prompt",
            "mcp",
            "llm",
            "claude",
            "orchestrate",
            "memory",
            "context",
            "subagent",
            "workflow",
            "rag",
        ],
    ),
    (
        "Marketing & SEO",
        &[
            "seo",
            "marketing",
            "ad",
            "campaign",
            "cro",
            "conversion",
            "social",
            "email",
            "content",
            "launch",
            "pricing",
            "copywrite",
        ],
    ),
    (
        "Integrations",
        &[
            "automation",
            "slack",
            "github",
            "jira",
            "zapier",
            "notion",
            "stripe",
            "hubspot",
            "gmail",
            "calendar",
            "asana",
            "trello",
            "linear",
        ],
    ),
    (
        "Mobile & Games",
        &[
            "ios", "android", "swift", "swiftui", "flutter", "unity", "game", "mobile", "godot",
            "unreal",
        ],
    ),
    (
        "Rust & Systems",
        &[
            "rust", "cpp", "golang", "go", "system", "kernel", "embedded", "assembly", "gpui",
        ],
    ),
    (
        "Product & Research",
        &[
            "product",
            "research",
            "user",
            "persona",
            "survey",
            "strategy",
            "roadmap",
            "interview",
            "journey",
            "stakeholder",
            "plan",
        ],
    ),
];

/// The category a skill is shown under: the one its author named, else the best fit from [`CATEGORIES`].
#[must_use]
pub fn category_of(skill: &Skill) -> String {
    match &skill.category {
        Some(own) => own.clone(),
        None => classify(&skill.name, &skill.description).to_owned(),
    }
}

/// The skills with every category settled, so a search never has to work it out again.
#[must_use]
pub fn with_categories(mut skills: Vec<Skill>) -> Vec<Skill> {
    for skill in &mut skills {
        skill.category = Some(category_of(skill));
    }
    skills
}

/// The category names, in the order they are shown, with `Other` last.
#[must_use]
pub fn category_names() -> Vec<&'static str> {
    CATEGORIES
        .iter()
        .map(|(name, _)| *name)
        .chain(["Other"])
        .collect()
}

/// [`CATEGORIES`] with every keyword trimmed to its stem, made once.
fn stemmed() -> &'static Vec<(&'static str, Vec<String>)> {
    static KEYS: std::sync::OnceLock<Vec<(&'static str, Vec<String>)>> = std::sync::OnceLock::new();
    KEYS.get_or_init(|| {
        CATEGORIES
            .iter()
            .map(|(name, keys)| (*name, keys.iter().map(|k| stem(k)).collect()))
            .collect()
    })
}

fn classify(name: &str, description: &str) -> &'static str {
    let (in_name, in_text) = (words(name), words(description));
    let mut best = ("Other", 0usize);
    for (category, keys) in stemmed() {
        let points: usize = keys
            .iter()
            .map(|key| 3 * usize::from(in_name.contains(key)) + usize::from(in_text.contains(key)))
            .sum();
        if points > best.1 {
            best = (category, points);
        }
    }
    best.0
}

/// A word with its ending trimmed, so the forms of one word meet.
fn stem(word: &str) -> String {
    let mut w = word.to_lowercase();
    for (suffix, least) in [
        ("ing", 6),
        ("ies", 5),
        ("ed", 5),
        ("es", 5),
        ("ly", 5),
        ("s", 4),
    ] {
        if w.len() >= least && w.ends_with(suffix) && !w.ends_with("ss") {
            w.truncate(w.len() - suffix.len());
            if suffix == "ies" {
                w.push('y');
            }
            break;
        }
    }
    w
}

/// The distinct meaningful words of a text, trimmed to their stems.
fn words(text: &str) -> HashSet<String> {
    ordered_words(text).into_iter().collect()
}

fn ordered_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 2 && !STOP.contains(&w.to_lowercase().as_str()))
        .map(stem)
        .collect()
}

/// Whether two words differ by at most one letter added, dropped or changed.
fn within_one(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (mut i, mut j, mut edits) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        match a.len().cmp(&b.len()) {
            std::cmp::Ordering::Greater => i += 1,
            std::cmp::Ordering::Less => j += 1,
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
        }
    }
    edits + (a.len() - i) + (b.len() - j) <= 1
}

/// A skill and how well it fits the query.
#[derive(Debug, Clone, Copy)]
pub struct Hit<'a> {
    pub skill: &'a Skill,
    pub score: f32,
}

/// Postings: for a word, the skills (by position) that hold it.
type Postings = BTreeMap<String, Vec<u32>>;

/// What a search needs, worked out once per list of skills instead of once per search: for each word, which skills
/// hold it in their name, their description or their category, and a table that finds a name one letter off by
/// looking up the word with each letter left out. A search then touches only the skills that share a word with the
/// query, so its cost does not grow with the number of skills installed.
#[derive(Debug, Default)]
pub struct SearchIndex {
    names: Vec<String>,
    by_name: Postings,
    by_text: Postings,
    by_category: Postings,
    /// A name word, and that word with each single letter left out, to the name words it stands for.
    near: HashMap<String, Vec<String>>,
}

fn with_one_left_out(word: &str) -> impl Iterator<Item = String> + '_ {
    let letters: Vec<char> = word.chars().collect();
    (0..letters.len()).map(move |skip| {
        letters
            .iter()
            .enumerate()
            .filter_map(|(at, c)| (at != skip).then_some(*c))
            .collect()
    })
}

fn add(postings: &mut Postings, word: String, doc: u32) {
    let list = postings.entry(word).or_default();
    if list.last() != Some(&doc) {
        list.push(doc);
    }
}

impl SearchIndex {
    /// Works out the index for `skills`; a search returns positions in this same slice.
    #[must_use]
    pub fn new(skills: &[Skill]) -> Self {
        let mut index = Self::default();
        for (at, skill) in skills.iter().enumerate() {
            let doc = u32::try_from(at).unwrap_or(u32::MAX);
            let name = ordered_words(&skill.name);
            index.names.push(name.join(" "));
            for word in name {
                add(&mut index.by_name, word, doc);
            }
            for word in words(&skill.description) {
                add(&mut index.by_text, word, doc);
            }
            for word in words(&category_of(skill)) {
                add(&mut index.by_category, word, doc);
            }
        }
        for word in index.by_name.keys().filter(|w| w.chars().count() >= 5) {
            for key in std::iter::once(word.clone()).chain(with_one_left_out(word)) {
                index.near.entry(key).or_default().push(word.clone());
            }
        }
        index
    }

    /// The positions of the skills that fit `query`, best first, at most `limit`, with their scores.
    // The counts are a few thousand at most, far inside what an `f32` holds exactly.
    #[allow(clippy::cast_precision_loss)]
    #[must_use]
    pub fn search(&self, query: &str, limit: usize) -> Vec<(usize, f32)> {
        let wanted = ordered_words(query);
        if wanted.is_empty() || limit == 0 {
            return Vec::new();
        }
        let total = self.names.len() as f32;
        let mut sums: HashMap<u32, (f32, usize)> = HashMap::new();
        for word in &wanted {
            let seen = self.by_name.get(word).map_or(0, Vec::len)
                + self.by_text.get(word).map_or(0, Vec::len);
            let rare = ((total + 1.0) / (seen as f32 + 1.0)).ln().max(0.5) + 1.0;
            // The best a skill does for this word in its name, its description and its category.
            let mut best: HashMap<u32, [f32; 3]> = HashMap::new();
            let mut note = |docs: &[u32], field: usize, worth: f32| {
                for doc in docs {
                    let slot = best.entry(*doc).or_insert([0.0; 3]);
                    slot[field] = slot[field].max(worth);
                }
            };
            for (key, docs) in &self.by_name {
                if key == word {
                    note(docs, 0, 6.0);
                } else if word.len() >= 3 && key.starts_with(word.as_str()) {
                    note(docs, 0, 4.0);
                } else if word.len() >= 3 && key.contains(word.as_str()) {
                    note(docs, 0, 3.0);
                }
            }
            if word.len() >= 5 {
                for key in std::iter::once(word.clone()).chain(with_one_left_out(word)) {
                    for close in self.near.get(&key).into_iter().flatten() {
                        if within_one(close, word)
                            && let Some(docs) = self.by_name.get(close)
                        {
                            note(docs, 0, 3.0);
                        }
                    }
                }
            }
            if let Some(docs) = self.by_text.get(word) {
                note(docs, 1, 2.0);
            }
            if word.len() >= 4 {
                for (key, docs) in self.by_text.range(word.clone()..) {
                    if !key.starts_with(word.as_str()) {
                        break;
                    }
                    note(docs, 1, 1.0);
                }
            }
            if let Some(docs) = self.by_category.get(word) {
                note(docs, 2, 1.5);
            }
            for (doc, [name, text, category]) in best {
                let got = name * rare + text * rare + category;
                if got > 0.0 {
                    let entry = sums.entry(doc).or_insert((0.0, 0));
                    entry.0 += got;
                    entry.1 += 1;
                }
            }
        }
        let whole = wanted.join(" ");
        let mut hits: Vec<(usize, f32)> = sums
            .into_iter()
            .map(|(doc, (sum, matched))| {
                let coverage = matched as f32 / wanted.len() as f32;
                let mut score = sum * (0.5 + 0.5 * coverage);
                if self.names.get(doc as usize).is_some_and(|n| *n == whole) {
                    score += 40.0;
                }
                (doc as usize, score)
            })
            .collect();
        hits.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then_with(|| self.names[a.0].len().cmp(&self.names[b.0].len()))
                .then_with(|| a.0.cmp(&b.0))
        });
        hits.truncate(limit);
        hits
    }
}

/// The skills that fit `query`, best first, at most `limit`. This builds the index each time; hold a
/// [`SearchIndex`] when the same skills are searched often.
#[must_use]
pub fn search<'a>(skills: &'a [Skill], query: &str, limit: usize) -> Vec<Hit<'a>> {
    SearchIndex::new(skills)
        .search(query, limit)
        .into_iter()
        .filter_map(|(at, score)| skills.get(at).map(|skill| Hit { skill, score }))
        .collect()
}

#[cfg(test)]
#[path = "skill_search_tests.rs"]
mod tests;
