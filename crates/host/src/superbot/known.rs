//! The page's Memory tab: what is kept of the person, and of their projects, each thing of which can be forgotten.

use serde::Serialize;
use vivianne_memory::sync::Part;

#[derive(Debug, Serialize)]
pub struct KnownFact {
    pub id: String,
    pub about: String,
    pub text: String,
    pub at: i64,
    /// `said`, `seen` or `learned`.
    pub from: &'static str,
}

fn part(name: &str) -> Result<Part, String> {
    Part::ALL
        .into_iter()
        .find(|p| p.name() == name)
        .ok_or_else(|| format!("There is no memory called {name}."))
}

/// # Errors
/// An unknown part.
pub async fn facts(name: &str) -> Result<Vec<KnownFact>, String> {
    let part = part(name)?;
    let lines = vivianne_memory::search::of_part(part).await;
    Ok(lines
        .into_iter()
        .map(|line| KnownFact {
            id: line.id,
            about: if line.about.is_empty() {
                "From conversations".to_owned()
            } else {
                line.about
            },
            text: line.text,
            at: line.at,
            from: match line.from {
                "read" => "seen",
                "guessed" => "learned",
                _ => "said",
            },
        })
        .collect())
}

/// # Errors
/// It is gone already, or could not be removed.
pub async fn forget(name: &str, id: &str) -> Result<(), String> {
    vivianne_memory::forget_id(part(name)?.root(), id)
        .await
        .map(drop)
}
