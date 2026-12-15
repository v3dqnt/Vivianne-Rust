//! Tests for `llama_manager.rs`.

use super::*;

fn config(ngl: u32, tuning: LlamaTuning) -> LlamaProcessConfig {
    LlamaProcessConfig {
        id: "t".into(),
        name: "t".into(),
        model_path: "m.gguf".into(),
        port: 8081,
        ngl,
        ctx_size: 32768,
        auto_start: false,
        engine: LocalEngine::LlamaCpp,
        tuning,
    }
}

fn has(args: &[String], pair: &[&str]) -> bool {
    args.windows(pair.len())
        .any(|w| w.iter().zip(pair).all(|(a, b)| a == b))
}

#[test]
fn untuned_endpoint_gets_the_memory_and_speed_defaults() {
    let args = llama_cpp_args(&config(NGL_ALL, LlamaTuning::default()));
    assert!(
        !args.iter().any(|a| a == "-ngl"),
        "offload-all must leave -ngl unset so --fit can work: {args:?}"
    );
    assert!(
        has(&args, &["-ctk", "q8_0"])
            && has(&args, &["-ctv", "q8_0"])
            && has(&args, &["-fa", "on"])
    );
    assert!(has(&args, &["--cache-reuse", "256"]));
    assert!(has(&args, &["--spec-type", "ngram-mod"]));
    assert!(has(&args, &["--cache-ram", "2048"]));
    assert!(!args.iter().any(|a| a == "--sleep-idle-seconds"));
    assert!(args.iter().any(|a| a == "--jinja"));
}

#[test]
fn explicit_values_opt_out_of_each_default() {
    let args = llama_cpp_args(&config(
        20,
        LlamaTuning {
            kv_cache_type: Some("f16".into()),
            cache_reuse: Some(0),
            speculative: Some("none".into()),
            cache_ram_mib: Some(0),
            sleep_idle_seconds: Some(600),
            extra_args: Some("--no-context-shift  -np 1".into()),
            ..Default::default()
        },
    ));
    assert!(has(&args, &["-ngl", "20"]));
    assert!(!args
        .iter()
        .any(|a| a == "-ctk" || a == "--cache-reuse" || a == "--spec-type"));
    assert!(has(&args, &["--cache-ram", "0"]));
    assert!(has(&args, &["--sleep-idle-seconds", "600"]));
    assert!(args.ends_with(&["--no-context-shift".to_string(), "-np".into(), "1".into()]));
}

#[test]
fn the_new_knobs_become_flags_and_unset_ones_add_nothing() {
    let plain = llama_cpp_args(&config(NGL_ALL, LlamaTuning::default()));
    for flag in [
        "--n-cpu-moe",
        "-ts",
        "-mg",
        "--no-mmap",
        "-b",
        "-ub",
        "-np",
        "-tb",
        "--temp",
        "--top-p",
        "--top-k",
        "--min-p",
        "--repeat-penalty",
        "--alias",
        "--chat-template",
        "--mmproj",
        "--lora",
        "--rope-scale",
    ] {
        assert!(
            !plain.iter().any(|a| a == flag),
            "{flag} must be absent by default"
        );
    }
    let args = llama_cpp_args(&config(
        NGL_ALL,
        LlamaTuning {
            n_cpu_moe: Some(24),
            tensor_split: Some("3,1".into()),
            main_gpu: Some(1),
            mmap: Some(false),
            batch_size: Some(2048),
            ubatch_size: Some(512),
            parallel: Some(2),
            threads_batch: Some(12),
            flash_attn: Some("off".into()),
            kv_cache_type: Some("f16".into()),
            temperature: Some(0.6),
            top_p: Some(0.95),
            top_k: Some(40),
            min_p: Some(0.05),
            repeat_penalty: Some(1.1),
            alias: Some("nemotron-local".into()),
            chat_template: Some("chatml".into()),
            mmproj: Some("C:/m/proj.gguf".into()),
            lora: Some("C:/m/a.gguf".into()),
            rope_scale: Some(2.0),
            ..LlamaTuning::default()
        },
    ));
    for pair in [
        ["--n-cpu-moe", "24"],
        ["-ts", "3,1"],
        ["-mg", "1"],
        ["-b", "2048"],
        ["-ub", "512"],
        ["-np", "2"],
        ["-tb", "12"],
        ["-fa", "off"],
        ["--temp", "0.6"],
        ["--top-p", "0.95"],
        ["--top-k", "40"],
        ["--min-p", "0.05"],
        ["--repeat-penalty", "1.1"],
        ["--alias", "nemotron-local"],
        ["--chat-template", "chatml"],
        ["--mmproj", "C:/m/proj.gguf"],
        ["--lora", "C:/m/a.gguf"],
        ["--rope-scale", "2"],
    ] {
        assert!(has(&args, &pair), "missing {pair:?} in {args:?}");
    }
    assert!(args.iter().any(|a| a == "--no-mmap"));
}

#[test]
fn a_tensor_split_that_is_not_numbers_is_dropped() {
    let args = llama_cpp_args(&config(
        NGL_ALL,
        LlamaTuning {
            tensor_split: Some("3,1; rm -rf".into()),
            ..LlamaTuning::default()
        },
    ));
    assert!(!args.iter().any(|a| a == "-ts"));
}

#[test]
fn flash_attention_follows_the_user_but_quantised_kv_defaults_it_on() {
    let on = llama_cpp_args(&config(NGL_ALL, LlamaTuning::default()));
    assert!(has(&on, &["-fa", "on"]));
    let auto = llama_cpp_args(&config(
        NGL_ALL,
        LlamaTuning {
            flash_attn: Some("auto".into()),
            ..LlamaTuning::default()
        },
    ));
    assert!(has(&auto, &["-fa", "auto"]) && has(&auto, &["-ctk", "q8_0"]));
    let junk = llama_cpp_args(&config(
        NGL_ALL,
        LlamaTuning {
            flash_attn: Some("maybe".into()),
            ..LlamaTuning::default()
        },
    ));
    assert!(has(&junk, &["-fa", "on"]));
}

#[test]
fn tuning_saved_before_the_new_fields_still_deserializes() {
    let t: LlamaTuning =
        serde_json::from_value(serde_json::json!({ "kvCacheType": "q4_0", "mlock": true }))
            .unwrap();
    assert_eq!(t.kv_cache_type.as_deref(), Some("q4_0"));
    assert!(t.speculative.is_none() && t.cache_ram_mib.is_none() && t.sleep_idle_seconds.is_none());
}
