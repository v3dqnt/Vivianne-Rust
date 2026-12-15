#![allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    clippy::unwrap_used,
    clippy::expect_used,
    missing_debug_implementations
)]
//! The apps Vivianne can connect to in one click.
//!
//! Every remote entry was checked against the live server: it speaks MCP
//! (Streamable HTTP), and its sign-in supports dynamic client registration,
//! so Vivianne can register herself and send the user to the app's own
//! approval page with no keys to copy. Where an app offers no such sign-in
//! (GitHub) the user pastes a token instead; where it has no hosted server at
//! all (Telegram, Slack bots, Discord, WhatsApp) a connector built into the
//! app talks to its API directly.

use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub secret: bool,
    pub placeholder: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub enum Kind {
    /// A hosted MCP server with self-service OAuth.
    OAuth { url: &'static str },
    /// A hosted MCP server that needs no sign-in.
    Open { url: &'static str },
    /// A hosted MCP server that takes a pasted token in a header.
    Token {
        url: &'static str,
        header: &'static str,
        prefix: &'static str,
    },
    /// Built into the app: talks to the service's API directly.
    Native,
}

#[derive(Debug, Clone, Copy)]
pub struct App {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    /// For the icon.
    pub domain: &'static str,
    pub kind: Kind,
    /// What to paste, for Token and Native apps.
    pub fields: &'static [Field],
    /// How to get it, in a sentence, and where.
    pub help: &'static str,
    pub help_url: &'static str,
}

const fn oauth(
    id: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    domain: &'static str,
    url: &'static str,
) -> App {
    App {
        id,
        name,
        category,
        description,
        domain,
        kind: Kind::OAuth { url },
        fields: &[],
        help: "",
        help_url: "",
    }
}

const fn open(
    id: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    domain: &'static str,
    url: &'static str,
) -> App {
    App {
        id,
        name,
        category,
        description,
        domain,
        kind: Kind::Open { url },
        fields: &[],
        help: "",
        help_url: "",
    }
}

const TOKEN: &[Field] = &[Field {
    key: "token",
    label: "Token",
    secret: true,
    placeholder: "",
}];

mod communication_work;
mod developer_knowledge;
mod finance_design;

/// Every app, in the order the list is shown.
const PARTS: [&[App]; 3] = [
    communication_work::APPS,
    finance_design::APPS,
    developer_knowledge::APPS,
];

/// Every app in the catalog.
pub fn all() -> impl Iterator<Item = &'static App> {
    PARTS.into_iter().flatten()
}

pub fn find(id: &str) -> Option<&'static App> {
    all().find(|a| a.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_tool_safe() {
        let mut seen = std::collections::HashSet::new();
        for a in all() {
            assert!(seen.insert(a.id), "duplicate {}", a.id);
            assert!(
                a.id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{}",
                a.id
            );
            if matches!(a.kind, Kind::Native | Kind::Token { .. }) {
                assert!(
                    !a.fields.is_empty()
                        && !a.help.is_empty()
                        && a.help_url.starts_with("https://"),
                    "{}",
                    a.id
                );
            }
        }
    }
    /// Every app that signs in publishes its sign-in details and lets an app
    /// register itself. Read-only: discovery, no registration.
    #[tokio::test]
    #[ignore = "network: run manually"]
    async fn every_sign_in_app_is_discoverable() {
        let checks = all().filter_map(|a| match a.kind {
            Kind::OAuth { url } => {
                Some(async move { (a.id, super::super::oauth::can_register(url).await) })
            }
            _ => None,
        });
        use futures::StreamExt;
        let mut results: Vec<_> = futures::stream::iter(checks)
            .buffer_unordered(8)
            .collect()
            .await;
        // A slow server under load isn't a broken one: retry those once, alone.
        for (id, r) in results.iter_mut() {
            if !matches!(r, Ok(true)) {
                if let Some(Kind::OAuth { url }) = find(id).map(|a| &a.kind) {
                    *r = super::super::oauth::can_register(url).await;
                }
            }
        }
        let failed: Vec<String> = results
            .into_iter()
            .filter_map(|(id, r)| match r {
                Ok(true) => None,
                Ok(false) => Some(format!("{id}: no registration endpoint")),
                Err(e) => Some(format!("{id}: {e}")),
            })
            .collect();
        assert!(failed.is_empty(), "{failed:#?}");
    }
}
