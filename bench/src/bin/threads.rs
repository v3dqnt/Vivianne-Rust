//! The saved-thread store: a full write, a load, appending one message, and listing many.

use std::io::Write;
use std::time::Instant;
use vivianne_bench::{WORKSPACE, emit, isolated, ms};
use vivianne_core::Message;
use vivianne_runtime::store::{self, SavedThread};

fn msg(i: usize) -> Message {
    let role = ["user", "assistant"][i % 2];
    let text = format!(
        "message {i}: {}",
        "the parser drops the last line when the input has no newline. ".repeat(12)
    );
    serde_json::from_value(
        serde_json::json!({"role": role, "text": text, "at": 1_700_000_000_000u64 + i as u64}),
    )
    .unwrap()
}
fn thread(id: &str, n: usize) -> SavedThread {
    SavedThread {
        id: id.into(),
        workspace: WORKSPACE.into(),
        title: "bench".into(),
        title_source: "auto".into(),
        provider: "fake".into(),
        model: "fake-1".into(),
        mode: Default::default(),
        updated_at: store::now(),
        history: (0..n).map(msg).collect(),
        parent: None,
    }
}

fn main() {
    let home = isolated();
    let dir = home.join("agent").join("threads");
    let path = |id: &str| dir.join(format!("{id}.jsonl"));
    for n in [10usize, 200, 2000] {
        let sz = format!("{n} messages");
        let (mut full, mut ff) = (Vec::new(), Vec::new());
        for k in 0..30 {
            let t = thread(&format!("full-{n}-{k}"), n);
            let s = Instant::now();
            store::save(&t).unwrap();
            full.push(ms(s));
            let s = Instant::now();
            let mut out = String::new();
            for m in &t.history {
                out.push_str(&serde_json::to_string(m).unwrap());
                out.push('\n');
            }
            let tmp = dir.join("floor.tmp");
            let mut f = std::fs::File::create(&tmp).unwrap();
            f.write_all(out.as_bytes()).unwrap();
            f.sync_all().unwrap();
            drop(f);
            std::fs::rename(&tmp, dir.join(format!("floor-{n}.bin"))).unwrap();
            ff.push(ms(s));
        }
        let bytes = std::fs::metadata(path(&format!("full-{n}-0")))
            .unwrap()
            .len();
        emit(
            "threads",
            "save new thread (full write)",
            &sz,
            &full,
            Some(&ff),
            &format!("{bytes} bytes; floor = serialize + temp + fsync + rename"),
        );

        let mut load = Vec::new();
        let mut lf = Vec::new();
        for _ in 0..40 {
            let s = Instant::now();
            let t = store::load(&format!("full-{n}-1")).unwrap();
            load.push(ms(s));
            assert_eq!(t.history.len(), n);
            let s = Instant::now();
            let raw = std::fs::read_to_string(path(&format!("full-{n}-1"))).unwrap();
            let all: Vec<Message> = raw
                .lines()
                .filter(|l| l.contains("\"type\":\"message\""))
                .map(|l| {
                    serde_json::from_str::<Message>(
                        &l[l.find("\"message\":").unwrap() + 10..l.len() - 1],
                    )
                    .unwrap()
                })
                .collect();
            assert_eq!(all.len(), n);
            lf.push(ms(s));
        }
        emit(
            "threads",
            "load thread",
            &sz,
            &load,
            Some(&lf),
            "warm cache; floor = read_to_string + one typed serde_json parse per message",
        );

        let mut t = thread(&format!("app-{n}"), n);
        store::save(&t).unwrap();
        let raw = dir.join(format!("floor-app-{n}.bin"));
        std::fs::copy(path(&t.id), &raw).unwrap();
        let (mut ap, mut af) = (Vec::new(), Vec::new());
        for k in 0..50 {
            t.history.push(msg(n + k));
            let s = Instant::now();
            store::save(&t).unwrap();
            ap.push(ms(s));
            let s = Instant::now();
            let line = format!(
                "{{\"type\":\"message\",\"message\":{}}}\n",
                serde_json::to_string(t.history.last().unwrap()).unwrap()
            );
            let mut f = std::fs::OpenOptions::new().append(true).open(&raw).unwrap();
            f.write_all(line.as_bytes()).unwrap();
            f.sync_data().unwrap();
            af.push(ms(s));
        }
        emit(
            "threads",
            "append one message (store::save of grown thread)",
            &sz,
            &ap,
            Some(&af),
            "the app's path: whole history re-serialized and hashed, only new lines appended; floor = serialize one + append + fdatasync",
        );
    }
    // list 500
    std::fs::remove_dir_all(&dir).unwrap();
    for k in 0..500 {
        store::save(&thread(&format!("list-{k}"), 20)).unwrap();
    }
    let total: u64 = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().metadata().unwrap().len())
        .sum();
    let (mut v, mut f) = (Vec::new(), Vec::new());
    for _ in 0..20 {
        let s = Instant::now();
        let l = store::list(WORKSPACE);
        v.push(ms(s));
        assert_eq!(l.len(), 500);
        let s = Instant::now();
        let mut rows = 0;
        for e in std::fs::read_dir(&dir).unwrap() {
            use std::io::{Read, Seek, SeekFrom};
            let p = e.unwrap().path();
            if p.extension().is_none_or(|x| x != "jsonl") {
                continue;
            }
            let mut file = std::fs::File::open(p).unwrap();
            let mut head = [0u8; 1024];
            let got = file.read(&mut head).unwrap();
            let len = file.metadata().unwrap().len();
            file.seek(SeekFrom::Start(len.saturating_sub(1024)))
                .unwrap();
            let mut tail = Vec::new();
            file.read_to_end(&mut tail).unwrap();
            std::hint::black_box((got, tail));
            rows += 1;
        }
        assert_eq!(rows, 500);
        f.push(ms(s));
    }
    emit(
        "threads",
        "list 500 threads (store::list)",
        "500 threads x 20 messages",
        &v,
        Some(&f),
        &format!(
            "{total} bytes on disk; list parses every thread in full; floor = open each, read first and last 1 KiB"
        ),
    );
}
