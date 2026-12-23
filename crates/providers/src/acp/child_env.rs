//! The environment a coding agent starts with. It is this process's without what looks like a credential, as for the
//! commands Vivianne runs itself, plus the agent's own maker's keys: Codex is not handed the key for Claude, nor the
//! other way round. `agentEnv` in `settings.json` names more variables to pass (`["GITHUB_TOKEN"]`).

use std::ffi::OsString;

/// Words that mark a variable as a credential wherever they appear in its name (as `vivianne_sandbox::env` has it; this
/// crate may not depend on that one).
const SECRET_WORDS: [&str; 10] = [
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "TOKEN",
    "CREDENTIAL",
    "API_KEY",
    "APIKEY",
    "ACCESS_KEY",
    "PRIVATE_KEY",
    "CONNECTION_STRING",
];

/// Prefixes of the credentials the makers of models hand out.
const MODEL_KEYS: &[&str] = &[
    "ANTHROPIC_",
    "OPENAI_",
    "AZURE_OPENAI_",
    "GEMINI_",
    "GOOGLE_",
    "GROQ_",
    "MISTRAL_",
    "DEEPSEEK_",
    "OPENROUTER_",
    "XAI_",
    "TOGETHER_",
    "FIREWORKS_",
    "DASHSCOPE_",
    "MOONSHOT_",
    "CEREBRAS_",
    "NVIDIA_",
];

fn is_credential(upper: &str) -> bool {
    upper.starts_with("VIV_")
        || upper.ends_with("_KEY")
        || matches!(upper, "SSH_AUTH_SOCK" | "GPG_AGENT_INFO")
        || SECRET_WORDS.iter().any(|word| upper.contains(word))
}

/// The credentials that are the agent's own, by prefix. `cloud` says Claude is set to run through Amazon or Google.
fn own(id: &str, cloud: bool) -> &'static [&'static str] {
    match id {
        "claude-acp" if cloud => &["ANTHROPIC_", "CLAUDE_", "AWS_", "GOOGLE_"],
        "claude-acp" => &["ANTHROPIC_", "CLAUDE_"],
        "codex-acp" => &["OPENAI_", "CODEX_", "AZURE_OPENAI_"],
        "gemini" => &["GEMINI_", "GOOGLE_"],
        "github-copilot-cli" | "github-copilot" => &["COPILOT_", "GH_TOKEN", "GITHUB_TOKEN"],
        "cursor" => &["CURSOR_"],
        "qwen-code" => &["QWEN_", "DASHSCOPE_", "OPENAI_"],
        "kimi" | "kimi-cli" => &["KIMI_", "MOONSHOT_"],
        // These run on whichever maker's key the person has.
        "opencode" | "goose" => MODEL_KEYS,
        _ => &[],
    }
}

/// Whether the agent `id` starts with the variable `name`.
fn passes(id: &str, cloud: bool, asked_for: &[String], name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    if upper.starts_with("VIV_") {
        return false;
    }
    !is_credential(&upper)
        || own(id, cloud)
            .iter()
            .any(|prefix| upper.starts_with(prefix))
        || asked_for
            .iter()
            .any(|wanted| wanted.eq_ignore_ascii_case(name))
}

/// The variables the person's settings say to pass to agents.
fn asked_for(settings: &serde_json::Value) -> Vec<String> {
    settings["agentEnv"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect()
}

/// What of this process's environment the agent `id` starts with.
pub(super) fn base(id: &str) -> Vec<(OsString, OsString)> {
    let asked_for = asked_for(&vivianne_ai::host::settings_blocking());
    let set = |name: &str| {
        std::env::var(name).is_ok_and(|value| !matches!(value.trim(), "" | "0" | "false"))
    };
    let cloud = set("CLAUDE_CODE_USE_BEDROCK") || set("CLAUDE_CODE_USE_VERTEX");
    std::env::vars_os()
        .filter(|(name, _)| passes(id, cloud, &asked_for, &name.to_string_lossy()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_gets_its_own_makers_key_and_no_one_elses() {
        let ok = |id: &str, name: &str| passes(id, false, &[], name);
        assert!(ok("claude-acp", "ANTHROPIC_API_KEY") && !ok("claude-acp", "OPENAI_API_KEY"));
        assert!(ok("codex-acp", "OPENAI_API_KEY") && !ok("codex-acp", "ANTHROPIC_API_KEY"));
        assert!(ok("opencode", "GROQ_API_KEY") && !ok("opencode", "GITHUB_TOKEN"));
        for id in ["claude-acp", "codex-acp", "opencode", "a-new-one"] {
            for name in [
                "DATABASE_PASSWORD",
                "AWS_SECRET_ACCESS_KEY",
                "VIV_HOME",
                "NPM_TOKEN",
            ] {
                assert!(!ok(id, name), "{id} {name}");
            }
            for name in ["PATH", "HOME", "USERPROFILE", "HTTPS_PROXY", "LANG"] {
                assert!(ok(id, name), "{id} {name}");
            }
        }
    }

    #[test]
    fn cloud_keys_go_to_claude_only_when_it_runs_there_and_the_person_can_name_more() {
        assert!(passes("claude-acp", true, &[], "AWS_SECRET_ACCESS_KEY"));
        let named = asked_for(&serde_json::json!({ "agentEnv": ["github_token", 5] }));
        assert!(passes("claude-acp", false, &named, "GITHUB_TOKEN"));
        assert!(!passes(
            "claude-acp",
            false,
            &["VIV_KEY".to_owned()],
            "VIV_KEY"
        ));
    }
}
