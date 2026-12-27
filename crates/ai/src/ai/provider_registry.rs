//! Provider registry — the single source of truth for "given a model's
//! `provider` id, which wire format does it speak and where does it live."
//!
//! Before this file existed, that answer was scattered: `loop_core.rs` had a
//! hand-written `match model.provider.as_str()` with inline hardcoded base
//! URLs, a provider-name-sniffing hack to detect misfiled OpenRouter keys, and
//! `"azure-openai" | "azureOpenai"` arms that didn't match the actual provider
//! id (`"azure-openai-responses"`, used consistently everywhere else — see
//! `env_api_keys.rs` and `ApiKeyManager.tsx`). Azure models silently fell
//! through to the OpenAI default case and got sent to `api.openai.com` with an
//! Azure deployment id as the model name — a 404 with no indication why.
//!
//! This registry is the fix: one table, one canonical provider-id spelling,
//! and dispatch keyed on `ApiKind` (the actual wire format) rather than on
//! provider name directly — a provider mismatch now fails loudly with a named
//! error instead of silently misrouting to whatever the `_` catch-all happened
//! to be.

/// Which request/response shape a provider speaks. Multiple providers can
/// share a kind (most of the OpenAI-compatible hosts do) — that's the point:
/// the *wire format* is what determines which stream function runs, not the
/// provider's identity, which only matters for API-key lookup and billing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKind {
    AnthropicMessages,
    /// OpenAI Chat Completions shape — covers every OpenAI-*compatible* host
    /// that only implements this legacy-but-still-supported endpoint (Groq,
    /// xAI, DeepSeek, Together, Fireworks, OpenRouter, Cerebras, NVIDIA NIM).
    /// Direct OpenAI no longer routes here — see `OpenAiResponses`.
    OpenAiChat,
    /// OpenAI's Responses API (`/v1/responses`) — direct OpenAI only. None of
    /// the OpenAI-compatible third-party hosts implement this endpoint.
    OpenAiResponses,
    GoogleGenerative,
    MistralChat,
    Bedrock,
    AzureOpenAiResponses,
}

pub struct ProviderSpec {
    /// `None` means there is no sensible default — the base URL is
    /// resource-specific and MUST come from the model's own `base_url` (Azure
    /// deployments, Bedrock regions). A model missing it in that case is a
    /// configuration error, not something to guess at.
    pub default_base_url: Option<&'static str>,
    pub api_kind: ApiKind,
}

/// What a provider needs before it can answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    /// One API key.
    Key,
    /// A sign-in, not a key.
    SignIn,
    /// An address of the person's own as well as credentials.
    Address,
    /// A server running on this computer; no key.
    Local,
}

/// One provider the engine can call.
pub struct Known {
    pub id: &'static str,
    pub name: &'static str,
    /// `None` when the address is the person's own.
    pub base: Option<&'static str>,
    pub api_kind: ApiKind,
    pub needs: Needs,
}

/// Every provider there is a route to. What offers a provider reads this list.
#[rustfmt::skip]
pub const PROVIDERS: &[Known] = &[
    Known { id: "anthropic", name: "Anthropic", base: Some("https://api.anthropic.com"), api_kind: ApiKind::AnthropicMessages, needs: Needs::Key },
    Known { id: "openai", name: "OpenAI", base: Some("https://api.openai.com/v1"), api_kind: ApiKind::OpenAiResponses, needs: Needs::Key },
    Known { id: "chatgpt", name: "ChatGPT plan", base: Some("https://api.openai.com/v1"), api_kind: ApiKind::OpenAiResponses, needs: Needs::SignIn },
    Known { id: "google", name: "Google", base: Some("https://generativelanguage.googleapis.com"), api_kind: ApiKind::GoogleGenerative, needs: Needs::Key },
    Known { id: "groq", name: "Groq", base: Some("https://api.groq.com/openai/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "xai", name: "xAI", base: Some("https://api.x.ai/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "deepseek", name: "DeepSeek", base: Some("https://api.deepseek.com/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "mistral", name: "Mistral", base: Some("https://api.mistral.ai/v1"), api_kind: ApiKind::MistralChat, needs: Needs::Key },
    Known { id: "together", name: "Together AI", base: Some("https://api.together.xyz/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "fireworks", name: "Fireworks AI", base: Some("https://api.fireworks.ai/inference/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "openrouter", name: "OpenRouter", base: Some("https://openrouter.ai/api/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "cerebras", name: "Cerebras", base: Some("https://api.cerebras.ai/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "nvidia-nim", name: "NVIDIA NIM", base: Some("https://integrate.api.nvidia.com/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "nebius", name: "Nebius Token Factory", base: Some("https://api.tokenfactory.nebius.com/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "sarvam", name: "Sarvam", base: Some("https://api.sarvam.ai/v2"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "huggingface", name: "Hugging Face", base: Some("https://router.huggingface.co/v1"), api_kind: ApiKind::OpenAiChat, needs: Needs::Key },
    Known { id: "cloudflare-workers-ai", name: "Cloudflare Workers AI", base: None, api_kind: ApiKind::OpenAiChat, needs: Needs::Address },
    Known { id: "bedrock", name: "Amazon Bedrock", base: None, api_kind: ApiKind::Bedrock, needs: Needs::Address },
    Known { id: "azure-openai-responses", name: "Azure OpenAI", base: None, api_kind: ApiKind::AzureOpenAiResponses, needs: Needs::Address },
    Known { id: "local", name: "A server on this computer", base: None, api_kind: ApiKind::OpenAiChat, needs: Needs::Local },
    Known { id: "ssm-moe", name: "ssm-moe on this computer", base: None, api_kind: ApiKind::OpenAiChat, needs: Needs::Local },
];

/// Canonical provider ids — must match `env_api_keys.rs`'s `get_api_key_env_vars`
/// and `ApiKeyManager.tsx`'s `PROVIDERS` list, since those are what actually
/// stores/looks up the credential. This table only adds the *routing* half.
pub fn provider_spec(provider: &str) -> Option<ProviderSpec> {
    use ApiKind::*;

    // User-defined providers (Settings → Providers → Custom providers): the
    // wire format the user picked is baked directly into the id itself as
    // `custom:<apiFormat>:<uuid>`, since this function is a pure string match
    // with no access to the custom-provider list in settings.json — encoding
    // it in the id avoids needing to thread app state through here. The
    // `<apiFormat>` segment matches gui-next's `CustomApiFormat` values
    // exactly (`customProviderStore.ts` generates ids this way), which are
    // already the same camelCase names as `ApiKind`'s wire-format identity.
    if let Some(rest) = provider.strip_prefix("custom:") {
        let api_kind = match rest.split(':').next().unwrap_or("") {
            "anthropicMessages" => AnthropicMessages,
            "openAiChat" => OpenAiChat,
            "openAiResponses" => OpenAiResponses,
            "googleGenerative" => GoogleGenerative,
            _ => return None,
        };
        // No default: always resource-specific, must come from the custom
        // provider's own configured base URL (same requirement as Azure/Bedrock).
        return Some(ProviderSpec { default_base_url: None, api_kind });
    }

    // The old app saved NVIDIA's key under either id.
    let id = if provider == "nvidia" { "nvidia-nim" } else { provider };
    PROVIDERS
        .iter()
        .find(|known| known.id == id)
        .map(|known| ProviderSpec { default_base_url: known.base, api_kind: known.api_kind })
}

/// Resolve the base URL to actually call: the model's own override always
/// wins (per-deployment Azure/Bedrock endpoints, self-hosted OpenAI-compatible
/// servers), falling back to the provider's known default.
pub fn resolve_base_url<'a>(spec: &'a ProviderSpec, model_base_url: Option<&'a str>) -> Option<&'a str> {
    model_base_url.or(spec.default_base_url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn azure_uses_the_canonical_id() {
        // The bug this registry exists to prevent: the old code checked
        // "azure-openai"/"azureOpenai", which never matches this real id.
        assert!(provider_spec("azure-openai-responses").is_some());
        assert_eq!(provider_spec("azure-openai-responses").unwrap().api_kind, ApiKind::AzureOpenAiResponses);
    }

    #[test]
    fn azure_and_bedrock_have_no_default_url() {
        assert!(provider_spec("azure-openai-responses").unwrap().default_base_url.is_none());
        assert!(provider_spec("bedrock").unwrap().default_base_url.is_none());
    }

    #[test]
    fn openai_compatible_hosts_share_the_chat_kind() {
        for p in ["groq", "xai", "deepseek", "together", "fireworks", "openrouter", "cerebras", "nvidia", "nvidia-nim", "huggingface", "cloudflare-workers-ai", "nebius", "sarvam"] {
            assert_eq!(provider_spec(p).unwrap_or_else(|| panic!("missing spec for {p}")).api_kind, ApiKind::OpenAiChat);
        }
    }

    #[test]
    fn nebius_resolves_to_its_token_factory() {
        let spec = provider_spec("nebius").unwrap();
        assert_eq!(resolve_base_url(&spec, None), Some("https://api.tokenfactory.nebius.com/v1"));
        // A model's own base URL (a dedicated endpoint) still wins.
        assert_eq!(resolve_base_url(&spec, Some("https://dedicated.example/v1")), Some("https://dedicated.example/v1"));
    }

    #[test]
    fn direct_openai_uses_the_responses_kind() {
        // Only api.openai.com implements /v1/responses — every OpenAI-*compatible*
        // third-party host (OpenRouter, Groq, ...) stays on Chat Completions.
        assert_eq!(provider_spec("openai").unwrap().api_kind, ApiKind::OpenAiResponses);
    }

    #[test]
    fn unknown_provider_returns_none_not_a_guess() {
        assert!(provider_spec("totally-made-up-provider").is_none());
    }

    #[test]
    fn custom_provider_id_encodes_its_own_api_kind() {
        assert_eq!(provider_spec("custom:anthropicMessages:abc-123").unwrap().api_kind, ApiKind::AnthropicMessages);
        assert_eq!(provider_spec("custom:openAiChat:abc-123").unwrap().api_kind, ApiKind::OpenAiChat);
        assert_eq!(provider_spec("custom:openAiResponses:abc-123").unwrap().api_kind, ApiKind::OpenAiResponses);
        assert_eq!(provider_spec("custom:googleGenerative:abc-123").unwrap().api_kind, ApiKind::GoogleGenerative);
        assert!(provider_spec("custom:openAiChat:abc-123").unwrap().default_base_url.is_none());
        assert!(provider_spec("custom:not-a-real-format:abc-123").is_none());
    }

    #[test]
    fn ssm_moe_is_openai_shape_with_no_default_url() {
        // ssm-moe is a local server on a user-chosen port — a default URL
        // here would be wrong for every user whose port isn't the default;
        // config MUST supply base_url per-model. Wire format is standard
        // OpenAI chat completions (see ssm-moe/src/server.rs).
        let spec = provider_spec("ssm-moe").expect("ssm-moe should be registered");
        assert_eq!(spec.api_kind, ApiKind::OpenAiChat);
        assert!(spec.default_base_url.is_none(), "ssm-moe base_url must come from model config");
    }

    #[test]
    fn model_base_url_override_wins() {
        let spec = provider_spec("openai").unwrap();
        assert_eq!(resolve_base_url(&spec, Some("https://my-proxy.example.com/v1")), Some("https://my-proxy.example.com/v1"));
        assert_eq!(resolve_base_url(&spec, None), Some("https://api.openai.com/v1"));
    }
}
