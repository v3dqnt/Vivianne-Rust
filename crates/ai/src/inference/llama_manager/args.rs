//! Part of `llama_manager.rs`.

use super::*;

/// llama-server arguments for an endpoint. Split out of `start` so the
/// defaulting rules above can be tested without spawning a process.
pub(crate) fn llama_cpp_args(config: &LlamaProcessConfig) -> Vec<String> {
    let mut args: Vec<String> = vec![
        "-m".into(),
        config.model_path.clone(),
        "--port".into(),
        config.port.to_string(),
        "--ctx-size".into(),
        config.ctx_size.to_string(),
        "--host".into(),
        "127.0.0.1".into(),
        // Without this, llama-server ignores the GGUF's embedded chat
        // template and falls back to a plain completion format: the model
        // still sees the `tools` schema in the prompt and tries to answer
        // with one, but the reply comes back as markdown-fenced JSON in
        // `content` with `finish_reason: "stop"` — never a real `tool_calls`
        // field — so Vivianne's agent loop can't act on it.
        "--jinja".into(),
    ];
    if config.ngl < NGL_ALL {
        args.extend(["-ngl".into(), config.ngl.to_string()]);
    }

    let t = &config.tuning;
    let set = |v: &Option<String>| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
    };
    if let Some(dev) = set(&t.device) {
        args.extend(["--device".into(), dev]);
    }
    if let Some(threads) = t.threads.filter(|n| *n > 0) {
        args.extend(["-t".into(), threads.to_string()]);
    }
    // Flash attention: the user's choice when set; otherwise on whenever the
    // KV cache is quantised (quantising V requires it).
    let flash = set(&t.flash_attn).filter(|f| matches!(f.as_str(), "on" | "off" | "auto"));
    let kv = set(&t.kv_cache_type).unwrap_or_else(|| DEFAULT_KV_CACHE_TYPE.into());
    if kv != "f16" {
        // Asking for Flash Attention explicitly means a build where auto
        // declines still gets a working K/V pair rather than failing to start.
        args.extend([
            "-fa".into(),
            flash.clone().unwrap_or_else(|| "on".into()),
            "-ctk".into(),
            kv.clone(),
            "-ctv".into(),
            kv,
        ]);
    } else if let Some(f) = flash {
        args.extend(["-fa".into(), f]);
    }
    if t.mlock {
        args.push("--mlock".into());
    }
    let reuse = t.cache_reuse.unwrap_or(DEFAULT_CACHE_REUSE);
    if reuse > 0 {
        args.extend(["--cache-reuse".into(), reuse.to_string()]);
    }
    let spec = set(&t.speculative).unwrap_or_else(|| DEFAULT_SPECULATIVE.into());
    if spec != "none" {
        args.extend(["--spec-type".into(), spec]);
    }
    args.extend([
        "--cache-ram".into(),
        t.cache_ram_mib.unwrap_or(DEFAULT_CACHE_RAM_MIB).to_string(),
    ]);
    if let Some(secs) = t.sleep_idle_seconds.filter(|s| *s > 0) {
        args.extend(["--sleep-idle-seconds".into(), secs.to_string()]);
    }
    // Placement.
    if let Some(n) = t.n_cpu_moe.filter(|n| *n > 0) {
        args.extend(["--n-cpu-moe".into(), n.to_string()]);
    }
    if let Some(ts) = set(&t.tensor_split).filter(|s| {
        s.chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | '/'))
    }) {
        args.extend(["-ts".into(), ts]);
    }
    if let Some(mg) = t.main_gpu {
        args.extend(["-mg".into(), mg.to_string()]);
    }
    if t.mmap == Some(false) {
        args.push("--no-mmap".into());
    }
    // Throughput.
    for (flag, v) in [
        ("-b", t.batch_size),
        ("-ub", t.ubatch_size),
        ("-np", t.parallel),
        ("-tb", t.threads_batch),
    ] {
        if let Some(n) = v.filter(|n| *n > 0) {
            args.extend([flag.into(), n.to_string()]);
        }
    }
    // Sampling defaults.
    let float = |flag: &str, v: Option<f32>, args: &mut Vec<String>| {
        if let Some(x) = v.filter(|x| x.is_finite() && *x >= 0.0) {
            args.extend([flag.to_string(), x.to_string()]);
        }
    };
    float("--temp", t.temperature, &mut args);
    float("--top-p", t.top_p, &mut args);
    float("--min-p", t.min_p, &mut args);
    float("--repeat-penalty", t.repeat_penalty, &mut args);
    if let Some(k) = t.top_k {
        args.extend(["--top-k".into(), k.to_string()]);
    }
    // The model.
    if let Some(a) = set(&t.alias) {
        args.extend(["--alias".into(), a]);
    }
    if let Some(c) = set(&t.chat_template) {
        args.extend(["--chat-template".into(), c]);
    }
    if let Some(p) = set(&t.mmproj) {
        args.extend(["--mmproj".into(), p]);
    }
    if let Some(p) = set(&t.lora) {
        args.extend(["--lora".into(), p]);
    }
    float("--rope-scale", t.rope_scale, &mut args);
    if let Some(extra) = t.extra_args.as_deref() {
        // Whitespace split, not a shell parse: these go straight to
        // `Command::args`, so nothing is interpreted by a shell and a quoted
        // value with spaces is not supported (nor needed by any flag). Last,
        // so a flag repeated here overrides the default above.
        args.extend(extra.split_whitespace().map(String::from));
    }
    args
}
