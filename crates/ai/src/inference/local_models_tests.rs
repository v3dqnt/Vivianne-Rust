//! Tests for `local_models.rs`.

use super::*;

/// A GGUF header with the keys llama.cpp writes, then a tokenizer array.
fn gguf(file_type: u32) -> Vec<u8> {
    fn s(v: &mut Vec<u8>, t: &str) {
        v.extend((t.len() as u64).to_le_bytes());
        v.extend(t.as_bytes());
    }
    let mut v = b"GGUF".to_vec();
    v.extend(3u32.to_le_bytes()); // version
    v.extend(0u64.to_le_bytes()); // tensors
    v.extend(5u64.to_le_bytes()); // kv count
    s(&mut v, "general.architecture");
    v.extend(8u32.to_le_bytes());
    s(&mut v, "nemotron_h");
    s(&mut v, "general.name");
    v.extend(8u32.to_le_bytes());
    s(&mut v, "Nemotron Test");
    s(&mut v, "tokenizer.ggml.tokens");
    v.extend(9u32.to_le_bytes());
    v.extend(8u32.to_le_bytes());
    v.extend(3u64.to_le_bytes());
    for t in ["a", "bb", "ccc"] {
        s(&mut v, t);
    }
    s(&mut v, "nemotron_h.context_length");
    v.extend(4u32.to_le_bytes());
    v.extend(131072u32.to_le_bytes());
    s(&mut v, "general.file_type");
    v.extend(4u32.to_le_bytes());
    v.extend(file_type.to_le_bytes());
    v
}

#[test]
fn a_gguf_header_says_what_the_weights_are() {
    let dir = std::env::temp_dir().join(format!("viv-gguf-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.gguf");
    std::fs::write(&path, gguf(39)).unwrap();
    let info = read_gguf_info(&path).unwrap();
    assert_eq!(info.architecture.as_deref(), Some("nemotron_h"));
    assert_eq!(info.name.as_deref(), Some("Nemotron Test"));
    assert_eq!(info.context_length, Some(131072));
    assert_eq!(info.format.as_deref(), Some("NVFP4"));
    assert!(info.format_note.is_some());
    std::fs::write(&path, gguf(15)).unwrap();
    assert_eq!(
        read_gguf_info(&path).unwrap().format.as_deref(),
        Some("Q4_K_M")
    );
    std::fs::write(&path, b"not a model").unwrap();
    assert!(read_gguf_info(&path).is_err());
    let _ = std::fs::remove_dir_all(dir);
}

fn hw(ram: f64, vram: f64, unified: bool) -> HardwareInfo {
    HardwareInfo {
        ram_gb: ram,
        cpu_threads: 8,
        gpus: if vram > 0.0 {
            vec![Gpu {
                name: "GPU".into(),
                vram_gb: vram,
            }]
        } else {
            vec![]
        },
        unified,
        os: "test",
    }
}

#[test]
fn fit_prefers_the_gpu_then_ram() {
    assert_eq!(fit(4.0, &hw(16.0, 8.0, false)), "well");
    assert_eq!(fit(8.0, &hw(32.0, 8.0, false)), "slow");
    assert_eq!(fit(20.0, &hw(16.0, 8.0, false)), "no");
    assert_eq!(fit(4.0, &hw(16.0, 0.0, false)), "slow");
    // Unified memory runs on the GPU up to ~70% of RAM.
    assert_eq!(fit(9.0, &hw(16.0, 16.0, true)), "well");
    assert_eq!(fit(12.0, &hw(16.0, 16.0, true)), "no");
}

#[test]
fn picks_this_platforms_build() {
    let names: Vec<String> = [
        "llama-b1-bin-win-cuda-x64.zip",
        "llama-b1-bin-win-vulkan-x64.zip",
        "llama-b1-bin-macos-arm64.zip",
        "llama-b1-bin-macos-x64.zip",
        "llama-b1-bin-ubuntu-x64.zip",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let got = pick_asset(&names).unwrap();
    if cfg!(windows) {
        assert!(got.ends_with("win-vulkan-x64.zip"));
    } else if cfg!(target_os = "macos") {
        assert!(got.contains("macos"));
    } else {
        assert!(got.ends_with("ubuntu-x64.zip"));
    }
}

#[test]
fn download_names_stay_in_the_folder() {
    assert!(safe_name("qwen3-0.6b-q8_0.gguf").is_ok());
    assert!(safe_name("../evil.gguf").is_err());
    assert!(safe_name("a\\b.gguf").is_err());
    assert!(safe_name(".hidden").is_err());
}
