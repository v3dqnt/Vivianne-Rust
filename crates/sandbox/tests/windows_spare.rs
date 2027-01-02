//! Phase 1 of the warm-shell design: is a pre-started single-use PowerShell worth building? Run by hand:
//! `cargo test -p vivianne-sandbox --test windows_spare -- --ignored --nocapture`. Only a fresh temporary folder is
//! written; the real `~/.viv` is never touched.
#![cfg(windows)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::pedantic)] // a measurement, asserts by panicking

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use vivianne_sandbox::confine::{self, Backend};
use vivianne_sandbox::policy::{Mode, Policy};
use vivianne_sandbox::runner;
use vivianne_sandbox::spawn::{self, Handle, Input, Output, Spec};

const RUNS: usize = 15;
const READ: &str =
    "[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::In.ReadLine()))";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("viv-sbx-spare-{nanos:x}"));
        assert_ne!(root, std::env::temp_dir());
        std::fs::create_dir_all(root.join("ws")).expect("ws");
        Self(root)
    }
    fn ws(&self) -> PathBuf {
        self.0.join("ws")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// One pass of the bootstrap: read a line, run it, note success.
fn pass() -> String {
    format!("$vok=$true; iex ({READ}+\"`n;`$global:vok=`$?\")|Out-Default; ")
}

/// The spare's script: one warm pass, the ready marker, then the real pass, then `tail`.
fn spare_script(warm: &str, tail: &str) -> String {
    let one = pass();
    let ready = one.replacen(
        "$vok=$true; ",
        "$vok=$true; [Console]::Out.Write('READY!'); [Console]::Out.Flush(); ",
        1,
    );
    format!("{one}{warm}{ready}{tail}")
}

fn early() -> String {
    let mark = "[Console]::Out.Write('DONE!'+[int](!$vok)); [Console]::Out.Flush(); ";
    spare_script(
        mark,
        &format!("{mark}[void][Console]::In.ReadLine(); Start-Sleep 5"),
    )
}

fn host() -> String {
    spare_script("", "if(!$vok){exit 1}")
}

fn b64(s: &str) -> Vec<u8> {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    for c in s.as_bytes().chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        for i in 0..4 {
            if i <= c.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize]);
            } else {
                out.push(b'=');
            }
        }
    }
    out.push(b'\n');
    out
}

fn argv(script: &str, confined: bool, ws: &Path) -> Vec<String> {
    let plain: Vec<String> = [
        "powershell",
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        script,
    ]
    .map(str::to_owned)
    .to_vec();
    if !confined {
        return plain;
    }
    runner::use_helper(PathBuf::from(env!("CARGO_BIN_EXE_viv-sandbox-run")));
    let policy = Policy::new(Mode::WorkspaceWrite, ws, &[]).expect("policy");
    confine::confine_with(Backend::WindowsAcl, &plain, &policy)
        .expect("confined")
        .argv
}

fn start(script: &str, confined: bool, ws: &Path, stdin: bool) -> Handle {
    let mut spec = Spec::new(argv(script, confined, ws), ws);
    spec.stdin = if stdin { Input::Pipe } else { Input::Ignore };
    spec.stdout = Output::Pipe;
    spec.stderr = Output::Pipe;
    spawn::spawn(spec).expect("spawn")
}

/// Reads stdout until it contains `needle`.
async fn until(h: &mut Handle, needle: &str) -> String {
    let out = h.stdout.as_mut().expect("stdout");
    let mut seen = Vec::new();
    let mut buf = [0u8; 4096];
    while !String::from_utf8_lossy(&seen).contains(needle) {
        let n = tokio::time::timeout(Duration::from_secs(30), out.read(&mut buf))
            .await
            .expect("timeout")
            .expect("read");
        assert!(
            n > 0,
            "stdout closed before {needle:?}: {}",
            String::from_utf8_lossy(&seen)
        );
        seen.extend_from_slice(&buf[..n]);
    }
    String::from_utf8_lossy(&seen).into_owned()
}

async fn to_end(h: &mut Handle) -> String {
    let mut s = String::new();
    h.stdout
        .as_mut()
        .expect("stdout")
        .read_to_string(&mut s)
        .await
        .expect("read");
    assert!(h.wait_for_exit(Duration::from_secs(30)).await, "exit");
    s
}

async fn ready(script: &str, confined: bool, ws: &Path) -> (Handle, f64) {
    let t = Instant::now();
    let mut h = start(script, confined, ws, true);
    let stdin = h.stdin.as_mut().expect("stdin");
    stdin.write_all(&b64("echo hello")).await.expect("warm");
    stdin.flush().await.expect("flush");
    until(&mut h, "READY!").await;
    (h, t.elapsed().as_secs_f64() * 1e3)
}

fn stats(name: &str, mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let med = v[v.len() / 2];
    println!(
        "{name:<34} med {med:7.1}  min {:7.1}  p90 {:7.1}  max {:7.1} ms",
        v[0],
        v[v.len() * 9 / 10],
        v[v.len() - 1]
    );
    med
}

async fn measure(confined: bool, ws: &Path) {
    println!(
        "--- {}",
        if confined {
            "confined (viv-sandbox-run)"
        } else {
            "unconfined"
        }
    );
    let (mut cold, mut ready_t, mut marker, mut result) = (vec![], vec![], vec![], vec![]);
    for _ in 0..RUNS {
        let t = Instant::now();
        let mut h = start("echo hello", confined, ws, false);
        let out = to_end(&mut h).await;
        assert!(out.contains("hello"), "{out}");
        cold.push(t.elapsed().as_secs_f64() * 1e3);
    }
    for _ in 0..RUNS {
        let (h, ms) = ready(&host(), confined, ws).await;
        ready_t.push(ms);
        drop(h);
    }
    for _ in 0..RUNS {
        let (mut h, _) = ready(&early(), confined, ws).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let t = Instant::now();
        let stdin = h.stdin.as_mut().expect("stdin");
        stdin.write_all(&b64("echo hello")).await.expect("cmd");
        stdin.flush().await.expect("flush");
        until(&mut h, "DONE!").await;
        marker.push(t.elapsed().as_secs_f64() * 1e3);
        drop(h);
    }
    for _ in 0..RUNS {
        let (mut h, _) = ready(&host(), confined, ws).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let t = Instant::now();
        let mut stdin = h.stdin.take().expect("stdin");
        stdin.write_all(&b64("echo hello")).await.expect("cmd");
        stdin.flush().await.expect("flush");
        drop(stdin);
        let out = to_end(&mut h).await;
        assert!(out.contains("hello"), "{out}");
        result.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let c = stats("cold echo", cold);
    stats("spare ready (spawn to READY!)", ready_t);
    let m = stats("spare marker received", marker);
    let r = stats("spare output + process dead", result);
    println!("gain cold/marker {:.1}x, cold/result {:.1}x", c / m, c / r);
}

#[tokio::test]
#[ignore = "a measurement, run by hand"]
async fn warm_spare_versus_cold_shell() {
    let scratch = Scratch::new();
    let ws = scratch.ws();
    measure(false, &ws).await;
    measure(true, &ws).await;
}
