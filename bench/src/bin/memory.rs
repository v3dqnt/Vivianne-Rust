//! The fact store: recall by kind of question, one durable write, the sync form, and opening it from disk.

use std::path::Path;
use std::time::Instant;
use vivianne_bench::{emit, full, isolated, ms, stats};
use vivianne_facts::facts::{About, Ask, Memory, New, Source};

const NAMES: &[&str] = &[
    "Asha", "Vikram", "Meera", "Kabir", "Nina", "Omar", "Lena", "Tom", "Sara", "Ivan",
];
const SLOTS: &[(&str, &str)] = &[
    ("likes", "enjoys"),
    ("uses", "uses"),
    ("has", "keeps"),
    ("speaks", "talks about"),
];
const THINGS: &[&str] = &[
    "copper", "river", "violin", "ledger", "saffron", "compass", "lantern", "marble", "orbit",
    "thicket", "harbor", "quartz",
];

fn new(about: About, slot: &str, value: &str, text: &str) -> New {
    New {
        about,
        of: None,
        slot: Some(slot.into()),
        value: value.into(),
        text: text.into(),
        source: Source::Said,
        began: None,
        ended: None,
        learned: None,
        evidence: None,
    }
}
fn filler(i: usize) -> New {
    let person = format!("{} F{}", NAMES[i % NAMES.len()], i / 40);
    let (slot, does) = SLOTS[i % SLOTS.len()];
    let value = format!("{} {} {}", THINGS[i % 12], THINGS[(i / 12) % 12], i);
    let text = format!("{person} {does} {value}");
    new(
        About::Named {
            name: person,
            kind: "person".into(),
            hint: None,
        },
        slot,
        &value,
        &text,
    )
}

fn recall(m: &Memory, q: &str) -> (usize, bool) {
    let f = m
        .recall(&Ask {
            request: q,
            limit: 5,
            as_of: None,
        })
        .unwrap();
    (
        f.hits.len(),
        f.hits.iter().any(|h| h.text == "I live in Pune"),
    )
}

fn main() {
    let home = isolated();
    let dir = home.join("facts");
    std::fs::create_dir_all(&dir).unwrap();
    let start = Instant::now();
    let sizes: &[usize] = if full() {
        &[100, 1000, 10_000, 50_000]
    } else {
        &[100, 1000, 10_000]
    };
    for &size in sizes {
        let sz = size.to_string();
        let path = dir.join(format!("m{size}.db"));
        let m = Memory::open(&path).unwrap();
        let t = Instant::now();
        m.remember(new(About::Me, "lives_in", "Pune", "I live in Pune"))
            .unwrap();
        for c in (0..size - 1).collect::<Vec<_>>().chunks(1000) {
            m.remember_all(c.iter().map(|&i| filler(i))).unwrap();
        }
        let seeded = ms(t);
        let count = m.count().unwrap();
        emit(
            "memory",
            "bulk seed (remember_all, 1000 per txn)",
            &sz,
            &[seeded],
            None,
            &format!("one run; stored count {count}"),
        );

        // recall, by kind of question
        for (label, q) in [
            ("planted fact", "where do I live"),
            ("named person", "what does Asha F1 enjoy"),
            ("value words", "who keeps a violin near the harbor"),
            (
                "long request",
                "help me plan the quartz and saffron release for the Atlas project next week",
            ),
        ] {
            let mut v = Vec::new();
            let mut last = (0, false);
            let g = Instant::now();
            while v.len() < 60 && (g.elapsed().as_secs() < 6 || v.len() < 10) {
                let t = Instant::now();
                last = recall(&m, q);
                v.push(ms(t));
            }
            let note = if label == "planted fact" {
                format!("{} hits, planted fact returned={}", last.0, last.1)
            } else {
                format!("{} hits", last.0)
            };
            // floor: a bare FTS5 top-5 query on the same database
            let c = rusqlite_floor(&path, q, v.len());
            emit(
                "memory",
                &format!("recall ({label})"),
                &sz,
                &v,
                Some(&c.0),
                &format!(
                    "{note}; floor = prepared FTS5 rank top-5 on same file ({} rows, not the same answer quality)",
                    c.1
                ),
            );
        }

        // write one fact, durable (synchronous=FULL)
        let mut w = Vec::new();
        let mut floor = Vec::new();
        let raw = dir.join(format!("raw{size}.bin"));
        std::fs::write(&raw, b"").unwrap();
        let g = Instant::now();
        let mut i = size + 10;
        while w.len() < 50 && (g.elapsed().as_secs() < 8 || w.len() < 10) {
            let fact = filler(i);
            i += 1;
            let t = Instant::now();
            m.remember(fact).unwrap();
            w.push(ms(t));
            let t = Instant::now();
            let mut f = std::fs::OpenOptions::new().append(true).open(&raw).unwrap();
            std::io::Write::write_all(&mut f, &[7u8; 4096]).unwrap();
            f.sync_data().unwrap();
            floor.push(ms(t));
        }
        emit(
            "memory",
            "write one fact (remember)",
            &sz,
            &w,
            Some(&floor),
            "interleaved; floor = append 4 KiB + fdatasync (durability kept)",
        );

        let file = std::fs::metadata(&path).unwrap().len()
            + std::fs::metadata(path.with_extension("db-wal")).map_or(0, |m| m.len());
        drop(m);
        // open it again and list the newest fact; floor: a bare open and one lookup by key on the same file
        let (mut open, mut first, mut total, mut floor) = (vec![], vec![], vec![], vec![]);
        for _ in 0..30 {
            let t = Instant::now();
            let m = Memory::open(&path).unwrap();
            open.push(ms(t));
            let q = Instant::now();
            assert_eq!(m.latest(1).unwrap().len(), 1);
            first.push(ms(q));
            total.push(ms(t));
            drop(m);
            let t = Instant::now();
            let c = rusqlite::Connection::open(&path).unwrap();
            let s: String = c
                .query_row("SELECT text FROM facts ORDER BY id DESC LIMIT 1", [], |r| {
                    r.get(0)
                })
                .unwrap();
            std::hint::black_box(s);
            floor.push(ms(t));
        }
        emit(
            "memory",
            "load from disk (Memory::open + latest(1))",
            &sz,
            &total,
            Some(&floor),
            &format!(
                "open {:.2} ms, latest(1) {:.2} ms",
                stats(&open).0,
                stats(&first).0
            ),
        );
        let m = Memory::open(&path).unwrap();
        let (mut sv, mut sf, mut ld) = (Vec::new(), Vec::new(), Vec::new());
        let mut packed = Vec::new();
        let g = Instant::now();
        while sv.len() < 20 && (g.elapsed().as_secs() < 8 || sv.len() < 5) {
            let t = Instant::now();
            packed = m.to_bytes().unwrap();
            sv.push(ms(t));
            let t = Instant::now();
            std::hint::black_box(std::fs::read(&path).unwrap().clone());
            sf.push(ms(t));
            let t = Instant::now();
            std::hint::black_box(Memory::from_bytes(&packed).unwrap());
            ld.push(ms(t));
        }
        let note = format!(
            "account-sync form (serialize + gzip fast), packed {} bytes, plain db {file} bytes",
            packed.len()
        );
        emit(
            "memory",
            "save whole memory to bytes (to_bytes)",
            &sz,
            &sv,
            Some(&sf),
            &format!("{note}; floor = read+copy of db, no compression"),
        );
        emit(
            "memory",
            "load whole memory from bytes (from_bytes)",
            &sz,
            &ld,
            Some(&sf),
            "gunzip + deserialize + schema check",
        );
        eprintln!("size {size} done at {:?}", start.elapsed());
    }
}

fn rusqlite_floor(path: &Path, q: &str, n: usize) -> (Vec<f64>, i64) {
    let c = rusqlite::Connection::open(path).unwrap();
    let words: Vec<String> = q
        .split_whitespace()
        .filter(|w| w.len() > 3)
        .map(|w| format!("\"{w}\""))
        .collect();
    let expr = words.join(" OR ");
    let mut v = Vec::new();
    for _ in 0..n {
        let t = Instant::now();
        let mut s = c.prepare_cached("SELECT f.text FROM words w JOIN facts f ON f.id=w.rowid WHERE w.words MATCH ?1 ORDER BY w.rank LIMIT 5").unwrap();
        let rows: Vec<String> = s
            .query_map([&expr], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        std::hint::black_box(rows);
        v.push(ms(t));
    }
    let count = c
        .query_row("SELECT count(*) FROM facts", [], |r| r.get(0))
        .unwrap();
    (v, count)
}
