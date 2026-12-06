//! Squash and merge, or auto-merge, with the message shown first: agent credit lines taken out when that setting is
//! on, people kept, and editable. A merge cannot be undone, so an interface confirms with this message.

use std::path::Path;

use serde::Serialize;
use vivianne_runtime::source_control::merge::{self, Prepared};
use vivianne_runtime::source_control::settings;

const SWITCHED_OFF: &str =
    "Removing agent credits is off for this project, so GitHub writes the message.";

/// A merge being looked at. Keep it and call `merge` once the person has confirmed.
#[derive(Debug, Clone)]
pub struct Merging {
    root: String,
    prepared: Prepared,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub headline: String,
    pub body: String,
    /// How many agent credit lines were taken out.
    pub removed: usize,
    /// Why GitHub writes the message itself, when it does; the message is then not editable.
    pub left_alone: Option<&'static str>,
}

/// Reads what a squash of pull request `number` would say.
pub async fn prepare(root: &str, number: u64) -> Result<Merging, String> {
    let strip = settings::effective(Path::new(root)).remove_agent_credits;
    let mut prepared = merge::prepare(root, number).await?;
    if !strip && prepared.left_alone.is_none() {
        prepared.left_alone = Some(SWITCHED_OFF);
    }
    Ok(Merging {
        root: root.to_owned(),
        prepared,
    })
}

impl Merging {
    #[must_use]
    pub fn message(&self) -> Message {
        Message {
            headline: self.prepared.draft.headline.clone(),
            body: self.prepared.draft.body.clone(),
            removed: self.prepared.draft.removed,
            left_alone: self.prepared.left_alone,
        }
    }

    /// What will be sent, with the person's edits where the message is ours.
    fn edited(&self, headline: &str, body: &str) -> Prepared {
        let mut send = self.prepared.clone();
        if send.left_alone.is_none() {
            headline.clone_into(&mut send.draft.headline);
            body.clone_into(&mut send.draft.body);
        }
        send
    }

    /// Merges now, or with `auto` turns auto-merge on. The message is fixed from here.
    pub async fn merge(&self, headline: &str, body: &str, auto: bool) -> Result<String, String> {
        merge::merge(&self.root, &self.edited(headline, body), auto).await
    }
}

#[cfg(test)]
mod tests {
    use vivianne_runtime::source_control::credits::Draft;

    use super::*;

    #[test]
    fn edits_go_out_only_when_the_message_is_ours() {
        let draft = Draft {
            headline: "h".to_owned(),
            body: "b".to_owned(),
            removed: 1,
        };
        let mut merging = Merging {
            root: ".".to_owned(),
            prepared: Prepared {
                id: "i".to_owned(),
                head: "s".to_owned(),
                draft,
                left_alone: None,
            },
        };
        assert_eq!(merging.edited("new", "text").draft.headline, "new");
        merging.prepared.left_alone = Some(SWITCHED_OFF);
        assert_eq!(merging.edited("new", "text").draft.headline, "h");
        assert_eq!(merging.message().removed, 1);
    }
}
