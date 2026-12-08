//! A picture that goes with a question or an option: a few boxes and arrows, declared as data. It is not Mermaid, SVG
//! or HTML, so it cannot run or load anything, costs the same on every model, and is drawn by the app with its own
//! drawing code. Everything here is a pure check (R1.5).

use serde::{Deserialize, Serialize};

pub const MAX_NODES: usize = 12;
pub const MAX_EDGES: usize = 20;
pub const MAX_LABEL: usize = 80;
const MAX_ID: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    #[default]
    Box,
    Service,
    Store,
    Person,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EdgeStyle {
    #[default]
    Solid,
    Dashed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Layout {
    #[default]
    LeftToRight,
    TopToBottom,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub kind: NodeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default)]
    pub style: EdgeStyle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Diagram {
    pub nodes: Vec<Node>,
    #[serde(default)]
    pub edges: Vec<Edge>,
    #[serde(default)]
    pub layout: Layout,
}

fn plain(text: &str, limit: usize) -> bool {
    let n = text.chars().count();
    (1..=limit).contains(&n) && !text.chars().any(char::is_control)
}

impl Diagram {
    /// Why this picture is refused, in words the model can act on. `Ok` when every limit holds: at most
    /// [`MAX_NODES`] nodes and [`MAX_EDGES`] edges, labels of at most [`MAX_LABEL`] characters with no control
    /// characters, unique node ids, and edges that join nodes that exist.
    pub fn check(&self) -> Result<(), String> {
        if self.nodes.is_empty() {
            return Err("a diagram needs at least one node".to_owned());
        }
        if self.nodes.len() > MAX_NODES {
            return Err(format!(
                "a diagram has at most {MAX_NODES} nodes; this has {}",
                self.nodes.len()
            ));
        }
        if self.edges.len() > MAX_EDGES {
            return Err(format!(
                "a diagram has at most {MAX_EDGES} edges; this has {}",
                self.edges.len()
            ));
        }
        let mut seen = std::collections::HashSet::new();
        for node in &self.nodes {
            if !plain(&node.id, MAX_ID)
                || !node
                    .id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            {
                return Err(format!(
                    "node id {:?} is not 1 to {MAX_ID} letters, digits, `_` or `-`",
                    node.id
                ));
            }
            if !seen.insert(node.id.as_str()) {
                return Err(format!("node id {:?} is used twice", node.id));
            }
            if !plain(&node.label, MAX_LABEL) {
                return Err(format!(
                    "the label of node {:?} is 1 to {MAX_LABEL} characters of plain text",
                    node.id
                ));
            }
        }
        for edge in &self.edges {
            for end in [&edge.from, &edge.to] {
                if !seen.contains(end.as_str()) {
                    return Err(format!(
                        "an edge joins {end:?}, which is not a node of this diagram"
                    ));
                }
            }
            if edge
                .label
                .as_deref()
                .is_some_and(|label| !plain(label, MAX_LABEL))
            {
                return Err(format!(
                    "the label of an edge is 1 to {MAX_LABEL} characters of plain text"
                ));
            }
        }
        Ok(())
    }

    /// The picture as lines of text, for a surface with no drawing (the terminal, a log): each node, then each edge.
    #[must_use]
    pub fn as_lines(&self) -> Vec<String> {
        let label_of = |id: &str| {
            self.nodes
                .iter()
                .find(|n| n.id == id)
                .map_or_else(|| id.to_owned(), |n| n.label.clone())
        };
        let mut lines: Vec<String> = self
            .nodes
            .iter()
            .map(|n| format!("[{}]", n.label))
            .collect();
        for e in &self.edges {
            let arrow = match e.style {
                EdgeStyle::Solid => "->",
                EdgeStyle::Dashed => "-->",
            };
            let via = e
                .label
                .as_ref()
                .map(|l| format!(" ({l})"))
                .unwrap_or_default();
            lines.push(format!(
                "{} {arrow} {}{via}",
                label_of(&e.from),
                label_of(&e.to)
            ));
        }
        lines
    }
}

#[cfg(test)]
#[path = "diagram_tests.rs"]
mod tests;
