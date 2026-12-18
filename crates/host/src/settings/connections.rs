//! Apps the agent can sign in to, and the MCP servers its tools come from. What is pasted to connect an app goes to
//! the key store and is not part of anything read from here.

use std::collections::HashMap;

use serde::Serialize;
use vivianne_tools::connections as apps;
/// Signing in to GitHub with its device flow, for the addon.
pub use vivianne_tools::connections::github_login;
use vivianne_tools::mcp::{self, McpServerConfig, McpTransportConfig};

pub use apps::{AppView, Connected};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Server {
    pub name: String,
    /// How it is reached, in words.
    pub kind: String,
    pub detail: String,
    pub tools: u32,
}

#[must_use]
pub fn server_view(config: &McpServerConfig, tools: usize) -> Server {
    let (kind, detail) = match &config.transport {
        McpTransportConfig::Stdio { command, args, .. } => (
            "Program",
            format!("{command} {}", args.join(" ")).trim().to_owned(),
        ),
        McpTransportConfig::Http { url, .. } => ("Web address", url.clone()),
        McpTransportConfig::Native { connector } => ("Built in", connector.clone()),
    };
    Server {
        name: config.name.clone(),
        kind: kind.to_owned(),
        detail,
        tools: u32::try_from(tools).unwrap_or(u32::MAX),
    }
}

/// Every app there is to connect, and which are connected, as whom.
///
/// # Errors
/// When the list could not be read.
pub async fn list() -> Result<Vec<AppView>, String> {
    apps::list().await
}

/// Connects an app with what was pasted, or with nothing for one that signs in through the browser.
///
/// # Errors
/// Something missing, a refused sign-in, or tools that could not be reached.
pub async fn connect(id: String, fields: HashMap<String, String>) -> Result<Connected, String> {
    apps::connect(id, (!fields.is_empty()).then_some(fields)).await
}

/// Gives up on a sign-in that is waiting for the browser.
///
/// # Errors
/// None today.
pub async fn cancel() -> Result<(), String> {
    apps::cancel().await
}

/// # Errors
/// When it could not be disconnected.
pub async fn disconnect(id: String) -> Result<(), String> {
    apps::disconnect(id).await
}

/// The file an app's icon is kept in, fetched from its site once.
///
/// # Errors
/// A name that is no site, or a site with no icon.
pub async fn icon(domain: &str) -> Result<String, String> {
    apps::icon_file(domain)
        .await
        .map(|path| path.display().to_string())
}

/// The connected servers and how many tools each offers, by name.
pub async fn servers() -> Vec<Server> {
    let configs = mcp::list_servers().await;
    let tools = mcp::list_all_tools().await;
    let mut servers: Vec<Server> = configs
        .iter()
        .map(|config| {
            server_view(
                config,
                tools
                    .iter()
                    .filter(|(server, _)| *server == config.name)
                    .count(),
            )
        })
        .collect();
    servers.sort_by(|a, b| a.name.cmp(&b.name));
    servers
}

/// What was typed as a server: a web address, or a program with its arguments. The name comes from it.
#[must_use]
pub fn server_from(text: &str) -> Option<McpServerConfig> {
    let text = text.trim();
    let transport = if text.starts_with("http://") || text.starts_with("https://") {
        McpTransportConfig::Http {
            url: text.to_owned(),
            headers: std::collections::HashMap::new(),
        }
    } else {
        let mut parts = text.split_whitespace();
        let command = parts.next()?.to_owned();
        McpTransportConfig::Stdio {
            command,
            args: parts.map(str::to_owned).collect(),
            env: std::collections::HashMap::new(),
        }
    };
    let name = match &transport {
        McpTransportConfig::Http { url, .. } => url
            .split("//")
            .nth(1)
            .and_then(|rest| rest.split(['/', ':']).next())
            .unwrap_or("server")
            .replace('.', "-"),
        McpTransportConfig::Native { connector } => connector.clone(),
        McpTransportConfig::Stdio { command, args, .. } => {
            // `npx -y @scope/server-name` is named for the package, not for npx.
            let named = args
                .iter()
                .rev()
                .find(|a| !a.starts_with('-'))
                .map_or(command.as_str(), String::as_str);
            named
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or(named)
                .trim_start_matches('@')
                .to_owned()
        }
    };
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    (!name.is_empty()).then_some(McpServerConfig {
        name,
        transport,
        timeout_ms: None,
        auth: None,
        allowed_tools: None,
    })
}

/// Adds the server typed and says how many tools it offers.
///
/// # Errors
/// Nothing typed, or a server that could not be reached.
pub async fn add_server(typed: &str) -> Result<u32, String> {
    let config = server_from(typed).ok_or("Type a web address, or a program and its arguments.")?;
    let tools = mcp::add_server(config).await?;
    Ok(u32::try_from(tools.len()).unwrap_or(u32::MAX))
}

/// # Errors
/// No server with that name.
pub async fn remove_server(name: &str) -> Result<(), String> {
    if mcp::remove_server(name).await {
        Ok(())
    } else {
        Err(format!("There is no server called {name}."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_server_is_a_web_address_or_a_program_named_for_what_it_runs() {
        let web = server_from("https://mcp.example.com/mcp").expect("a server");
        assert!(matches!(web.transport, McpTransportConfig::Http { .. }));
        assert_eq!(web.name, "mcp-example-com");
        let program = server_from("npx -y @modelcontextprotocol/server-memory").expect("a server");
        assert_eq!(program.name, "server-memory");
        assert!(
            matches!(&program.transport, McpTransportConfig::Stdio { command, args, .. } if command == "npx" && args.len() == 2)
        );
        assert!(server_from("   ").is_none());
    }

    #[test]
    fn a_server_is_shown_by_how_it_is_reached() {
        let shown = server_view(&server_from("npx -y server-memory").expect("a server"), 3);
        assert_eq!(
            (shown.kind.as_str(), shown.detail.as_str(), shown.tools),
            ("Program", "npx -y server-memory", 3)
        );
    }
}
