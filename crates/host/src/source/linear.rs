//! Linear's open issues assigned to the person, offered on the Issues page when a Linear key is saved.

use serde::Serialize;
use vivianne_tools::connections::linear;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Issue {
    pub identifier: String,
    pub title: String,
    pub url: String,
    pub state: String,
    pub priority: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Assigned {
    pub issues: Vec<Issue>,
    /// Linear has more than are listed.
    pub more: bool,
}

/// Whether Linear is set up.
pub async fn connected() -> bool {
    linear::account().await.is_some()
}

pub async fn assigned() -> Result<Assigned, String> {
    let found = linear::assigned().await?;
    Ok(Assigned {
        issues: found
            .issues
            .into_iter()
            .map(|i| Issue {
                identifier: i.identifier,
                title: i.title,
                url: i.url,
                state: i.state,
                priority: i.priority,
            })
            .collect(),
        more: found.more,
    })
}
