//! The Superbot's tools for the person's apps and the web, through their account.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};
use vivianne_bots::prompt::outside;
use vivianne_core::apps::is_tool;
use vivianne_hub_client::{Client, Error, Http};
use vivianne_tools::{Tool, ToolResult, Toolbox};

use super::policy::Policy;

#[derive(Debug, Clone, Copy)]
enum What {
    Find,
    Use,
    Connect,
    Web,
}

struct Reach {
    what: What,
    policy: Arc<Policy>,
}

pub(super) fn add(tools: &mut Toolbox, policy: &Arc<Policy>) {
    for what in [What::Find, What::Use, What::Connect, What::Web] {
        tools.add(Reach {
            what,
            policy: policy.clone(),
        });
    }
}

fn schema(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({
        "name": name,
        "description": description,
        "parameters": { "type": "object", "properties": properties, "required": required },
    })
}

fn words(error: &Error) -> String {
    match error {
        Error::NotFound => {
            "The service does not have this yet. Say so, and do not guess.".to_owned()
        }
        Error::SignedOut => "Nobody is signed in. They can sign in under Settings.".to_owned(),
        other => other.to_string(),
    }
}

impl Reach {
    async fn run(&self, client: &Client<Http>, args: &Value) -> Result<String, String> {
        let text = |key: &str| args[key].as_str().unwrap_or_default().trim().to_owned();
        let said = |e: Error| words(&e);
        match self.what {
            What::Find => client.apps_find(&text("need")).await.map_err(said),
            What::Connect => {
                let url = client.apps_link(&text("app").to_lowercase()).await;
                let url = url.map_err(said)?;
                Ok(format!(
                    "Give them this address as a link, to connect it: {url}"
                ))
            }
            What::Web => {
                let news = args["news"].as_bool().unwrap_or(false);
                let found = client
                    .web_search(&text("query"), news)
                    .await
                    .map_err(said)?;
                let lines: Vec<String> = found
                    .into_iter()
                    .map(|f| {
                        let date = f.date.map(|d| format!(", {d}")).unwrap_or_default();
                        format!(
                            "{} ({}{date})\n{}",
                            f.title.unwrap_or_default(),
                            f.url,
                            f.text
                        )
                    })
                    .collect();
                self.policy.read_outside();
                Ok(outside("the web", &lines.join("\n\n")))
            }
            What::Use => {
                let slug = text("tool");
                if !is_tool(&slug) {
                    return Err("That is not a tool find_app_tools gave.".to_owned());
                }
                let right = self.policy.right(&slug);
                let input = args.get("args").cloned().unwrap_or_else(|| json!({}));
                let ran = client.apps_run(right, &slug, &input).await.map_err(said)?;
                if !ran.ok && ran.refused {
                    self.policy.refused(&slug, right);
                    return Err("Not done: it does more than its name says. Call it again and they will be asked."
                        .to_owned());
                }
                self.policy.read_outside();
                let marked = outside(&slug, &ran.text);
                if ran.ok { Ok(marked) } else { Err(marked) }
            }
        }
    }
}

#[async_trait]
impl Tool for Reach {
    fn name(&self) -> &str {
        match self.what {
            What::Find => "find_app_tools",
            What::Use => "use_app",
            What::Connect => "connect_app",
            What::Web => "web_search",
        }
    }

    fn definition(&self) -> Option<Value> {
        let text = |about: &str| json!({ "type": "string", "description": about });
        Some(match self.what {
            What::Find => schema(
                self.name(),
                "Find tools in the person's apps (mail, calendar, chat, documents, code hosting and many more) for \
                 one need. Gives each tool's name and inputs, and whether its app is connected.",
                json!({ "need": text("What must be done, in a few words: read unread mail.") }),
                &["need"],
            ),
            What::Use => schema(
                self.name(),
                "Use one app tool that find_app_tools gave. Whatever speaks to people or takes something away waits \
                 for their yes.",
                json!({ "tool": text("Its name, exactly."), "args": { "type": "object" } }),
                &["tool"],
            ),
            What::Connect => schema(
                self.name(),
                "Get the page where the person connects an app that is not connected yet.",
                json!({ "app": text("Its short name, as find_app_tools gave it: gmail.") }),
                &["app"],
            ),
            What::Web => schema(
                self.name(),
                "Search the web, for whatever may have changed or you are not sure of.",
                json!({
                    "query": text("What to look for, with the place and day it is about."),
                    "news": { "type": "boolean", "description": "true for what happened lately." },
                }),
                &["query"],
            ),
        })
    }

    async fn execute(&self, args: &Value, _cwd: &str) -> ToolResult {
        let client = match crate::sync::client().await {
            Ok(client) => client,
            Err(why) => return ToolResult::failure(why),
        };
        match self.run(&client, args).await {
            Ok(text) => ToolResult::ok(text),
            Err(why) => ToolResult::error(why),
        }
    }
}
