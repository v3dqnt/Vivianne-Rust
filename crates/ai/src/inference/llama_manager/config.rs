//! Part of `llama_manager.rs`.

use super::*;

/// Which local inference server backend an endpoint runs. Both speak GGUF
/// and both end up exposing an OpenAI-compatible `/v1` API, so everything
/// downstream of process management (model routing, chat dispatch) is
/// engine-agnostic — only the spawn command and health-check path differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LocalEngine {
    LlamaCpp,
    MistralRs,
}

impl Default for LocalEngine {
    /// Existing persisted `settings.json` entries predate this field —
    /// `#[serde(default)]` on `LlamaProcessConfig::engine` falls back to
    /// this so they keep working as llama.cpp endpoints exactly as before.
    fn default() -> Self {
        LocalEngine::LlamaCpp
    }
}

/// Mirrors the frontend's `LlamaEndpointConfig` fields relevant to process
/// management — created from the Tauri command parameters.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlamaProcessConfig {
    pub id: String,
    pub name: String,
    /// Absolute path to the GGUF model file.
    pub model_path: String,
    /// Server port.
    pub port: u16,
    /// GPU layers to offload (0 = CPU only, 999 = all).
    pub ngl: u32,
    /// Context size.
    pub ctx_size: u32,
    /// Whether to auto-start on app launch.
    pub auto_start: bool,
    #[serde(default)]
    pub engine: LocalEngine,
    /// Performance tuning. Every field is optional and defaults to "let the
    /// engine decide", so an endpoint saved before these existed behaves
    /// exactly as it did.
    #[serde(default)]
    pub tuning: LlamaTuning,
}

/// Optional llama.cpp performance knobs.
///
/// Measured on this machine (RTX 4060 Laptop, Qwen2.5-Coder-7B Q4_K_M, Vulkan
/// build 10068, llama-bench pp512/tg64) to decide which of these are worth
/// exposing at all:
///
///   auto device      pp 1954 t/s   tg 48.9 t/s
///   pinned Vulkan1   pp 1952 t/s   tg 48.0 t/s   (the discrete GPU)
///   pinned Vulkan0   pp   80 t/s   tg  7.7 t/s   (the Intel iGPU)
///   Vulkan1 + q8_0 KV pp 1952 t/s  tg 48.0 t/s
///
/// Two conclusions drove what is here. Auto device selection already picks the
/// right GPU, so `device` is an escape hatch rather than a fix — but the 24x
/// spread between the two devices is why an escape hatch has to exist at all.
/// And q8_0 KV cache costs nothing measurable in throughput while halving KV
/// memory, which on an 8GB card is what decides how much context actually
/// fits.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LlamaTuning {
    /// `-t`. None lets llama.cpp choose; it defaults to a count derived from
    /// the whole CPU, which over-subscribes on hybrid P+E-core machines.
    #[serde(default)]
    pub threads: Option<u32>,
    /// `--device`, e.g. "Vulkan1". None keeps auto-selection.
    #[serde(default)]
    pub device: Option<String>,
    /// `-ctk`/`-ctv`, e.g. "q8_0". None means q8_0 (see the measurements
    /// above: same throughput, half the KV memory); "f16" opts back out.
    #[serde(default)]
    pub kv_cache_type: Option<String>,
    /// `--mlock`. Keeps weights resident instead of letting the OS page them
    /// out; can fail without the privilege, so it stays opt-in.
    #[serde(default)]
    pub mlock: bool,
    /// `--cache-reuse`. Server default is 0 (off); None here means
    /// `DEFAULT_CACHE_REUSE`, Some(0) turns it off. Lets the server salvage
    /// chunks of the KV cache when the prompt diverges mid-way and then
    /// re-converges — which is what a compaction pass, or the agent loop
    /// shrinking an old tool result, does to an agent's conversation.
    #[serde(default)]
    pub cache_reuse: Option<u32>,
    /// `--spec-type`. None means `ngram-mod`: lossless speculative decoding
    /// that drafts from n-grams already seen in the context, so it needs no
    /// draft model and costs ~16 MB. An agent rewriting code it just read is
    /// the best case for it — measured here (MiniCPM 1B, RTX 4060, 900-token
    /// code rewrite) at 265 → 511 tokens/s once the prompt was cached.
    /// "none" turns it off; any other value is passed through verbatim.
    #[serde(default)]
    pub speculative: Option<String>,
    /// `--cache-ram` in MiB: host-RAM prompt cache that idle slots are saved
    /// to. The server's default is 8192 MiB, which on a 16 GB laptop is half
    /// the machine held for cache hits between conversations. None means
    /// `DEFAULT_CACHE_RAM_MIB`; -1 is unlimited, 0 disables it.
    #[serde(default)]
    pub cache_ram_mib: Option<i32>,
    /// `--sleep-idle-seconds`: unload the model after this long without a
    /// request, and reload it on the next one. Returns the whole VRAM/RAM
    /// allocation to the machine while nobody is talking to the model. The
    /// health poll does not count as a request (checked against build
    /// 10068), so a sleeping server still reads as Running. None/0 = never.
    #[serde(default)]
    pub sleep_idle_seconds: Option<u32>,
    /// Raw extra flags, split on whitespace. The escape hatch: llama.cpp gains
    /// flags faster than this struct can track them, and without this the only
    /// way to pass one was to not use the app.
    #[serde(default)]
    pub extra_args: Option<String>,

    // ── Placement ──────────────────────────────────────────────────────────
    /// `--n-cpu-moe N`: keep the expert weights of the first N layers on the
    /// CPU. Lets a large mixture-of-experts model run with its attention on
    /// the GPU when the experts don't fit in VRAM.
    #[serde(default)]
    pub n_cpu_moe: Option<u32>,
    /// `-ts`, e.g. "3,1": how to split the model across several GPUs.
    #[serde(default)]
    pub tensor_split: Option<String>,
    /// `-mg`: the GPU that holds the small tensors and scratch.
    #[serde(default)]
    pub main_gpu: Option<u32>,
    /// `false` passes `--no-mmap`: read the file into RAM instead of mapping it.
    #[serde(default)]
    pub mmap: Option<bool>,

    // ── Throughput ─────────────────────────────────────────────────────────
    /// `-b`: logical batch size.
    #[serde(default)]
    pub batch_size: Option<u32>,
    /// `-ub`: physical batch size.
    #[serde(default)]
    pub ubatch_size: Option<u32>,
    /// `-np`: parallel slots. Each one divides the context size.
    #[serde(default)]
    pub parallel: Option<u32>,
    /// `-tb`: threads used for prompt processing, when different from `-t`.
    #[serde(default)]
    pub threads_batch: Option<u32>,
    /// `-fa`: "on", "off" or "auto". Unset keeps the default (on whenever the
    /// KV cache is quantised).
    #[serde(default)]
    pub flash_attn: Option<String>,

    // ── Sampling defaults, used when a request doesn't set its own ─────────
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub top_p: Option<f32>,
    #[serde(default)]
    pub top_k: Option<u32>,
    #[serde(default)]
    pub min_p: Option<f32>,
    #[serde(default)]
    pub repeat_penalty: Option<f32>,

    // ── The model itself ───────────────────────────────────────────────────
    /// `--alias`: the name the server reports for the model.
    #[serde(default)]
    pub alias: Option<String>,
    /// `--chat-template`: a built-in template name, overriding the GGUF's.
    #[serde(default)]
    pub chat_template: Option<String>,
    /// `--mmproj`: the vision projector file for a multimodal model.
    #[serde(default)]
    pub mmproj: Option<String>,
    /// `--lora`: a LoRA adapter file.
    #[serde(default)]
    pub lora: Option<String>,
    /// `--rope-scale`: context extension factor.
    #[serde(default)]
    pub rope_scale: Option<f32>,
}
