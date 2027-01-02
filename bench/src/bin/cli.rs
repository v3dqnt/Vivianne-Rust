//! How long `viv` takes from being started to exiting. Runs after `threads`, whose 500 saved threads it lists.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

use vivianne_bench::{emit, isolated, ms};

fn run(program: &Path, args: &[&str], cwd: &Path, code: i32) -> (f64, Vec<u8>) {
    let t = Instant::now();
    let out = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let took = ms(t);
    assert_eq!(
        out.status.code(),
        Some(code),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    (took, out.stdout)
}

fn main() {
    let home = isolated();
    let cwd = home.parent().unwrap().join("cli-cwd");
    std::fs::create_dir_all(&cwd).unwrap();
    let viv = std::path::PathBuf::from(std::env::var_os("VIV_BENCH_VIV").expect("VIV_BENCH_VIV"));
    let noop = std::env::current_exe()
        .unwrap()
        .with_file_name(format!("noop{}", std::env::consts::EXE_SUFFIX));
    let measure = |name: &str, size: &str, args: &[&str], code: i32, n: usize| {
        // The first start is left out: it may include an antivirus scan of a new binary.
        run(&viv, args, &cwd, code);
        let (mut ours, mut floor) = (vec![], vec![]);
        for _ in 0..n {
            ours.push(run(&viv, args, &cwd, code).0);
            floor.push(run(&noop, &[], &cwd, 0).0);
        }
        emit(
            "cli",
            name,
            size,
            &ours,
            Some(&floor),
            "warm start; floor = an empty Rust program started the same way",
        );
    };
    let bytes = std::fs::metadata(&viv).unwrap().len();
    std::fs::write(
        vivianne_bench::out_dir().join("viv_bytes"),
        bytes.to_string(),
    )
    .unwrap();

    let (_, out) = run(&viv, &["sessions", "--json"], &cwd, 0);
    let listed: serde_json::Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(listed["total"], 500, "the threads group leaves 500 threads");
    measure(
        "viv.exe `sessions` (reads all threads)",
        "500 threads x 20 messages",
        &["sessions"],
        0,
        20,
    );
    // The simplest commands are timed on an empty home, as the baseline was.
    std::fs::remove_dir_all(home.join("agent")).unwrap();
    measure(
        "viv.exe start, simplest command (`viv config`, usage error)",
        "viv binary",
        &["config"],
        2,
        40,
    );
    measure(
        "viv.exe `config list` (loads settings)",
        "empty home",
        &["config", "list"],
        0,
        40,
    );
}
