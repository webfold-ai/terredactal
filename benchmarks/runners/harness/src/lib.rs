//! Shared driver for the Rust PII-detector runners.
//!
//! Uniform contract (identical to the Python runner):
//!   argv[1] = path to corpus.jsonl  ({"id":N,"text":"..."} per line)
//!   argv[2] = repeats (timed passes over the whole corpus); default 100
//!
//!   stdout = detections JSONL, one line per doc:
//!            {"id":N,"dets":[{"start":S,"end":E,"type":"RAW_TOOL_TYPE"}]}
//!   stderr = one JSON line of timing/resource stats.
//!
//! The caller supplies a `build` closure (constructs the detector, timed once as
//! `init`) and a `detect` closure (`&Detector, &str -> Vec<(start,end,type)>`).

use std::io::{BufWriter, Write};
use std::time::Instant;

#[derive(serde::Deserialize)]
struct Doc {
    id: u64,
    text: String,
}

/// Peak resident set size of this process, in kB, from `/proc/self/status` (VmHWM).
fn peak_rss_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .and_then(|v| v.parse().ok())
        })
        .unwrap_or(0)
}

pub fn run<D, B, F>(tool: &str, build: B, detect: F)
where
    B: FnOnce() -> D,
    F: Fn(&D, &str) -> Vec<(usize, usize, String)>,
{
    let args: Vec<String> = std::env::args().collect();
    let corpus_path = args.get(1).expect("usage: <corpus.jsonl> [repeats]");
    let repeats: u64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(100);

    let raw = std::fs::read_to_string(corpus_path).expect("read corpus");
    let docs: Vec<Doc> = raw
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).expect("parse corpus line"))
        .collect();
    let corpus_bytes: usize = docs.iter().map(|d| d.text.len()).sum();

    // init (detector construction) timed once
    let t0 = Instant::now();
    let detector = build();
    let init_us = t0.elapsed().as_micros();

    // one detection pass for the accuracy artifact (untimed)
    let out = std::io::stdout();
    let mut w = BufWriter::new(out.lock());
    for d in &docs {
        let dets = detect(&detector, &d.text);
        let items: Vec<String> = dets
            .iter()
            .map(|(s, e, t)| format!("{{\"start\":{s},\"end\":{e},\"type\":{}}}", json_str(t)))
            .collect();
        writeln!(w, "{{\"id\":{},\"dets\":[{}]}}", d.id, items.join(",")).unwrap();
    }
    w.flush().unwrap();

    // warmup (untimed)
    for d in &docs {
        std::hint::black_box(detect(&detector, &d.text));
    }

    // timed passes
    let t1 = Instant::now();
    let mut found: u64 = 0;
    for _ in 0..repeats {
        for d in &docs {
            found += std::hint::black_box(detect(&detector, &d.text)).len() as u64;
        }
    }
    let elapsed = t1.elapsed().as_secs_f64();

    let total_docs = docs.len() as u64 * repeats;
    let total_bytes = corpus_bytes as u64 * repeats;
    let docs_per_s = total_docs as f64 / elapsed;
    let mb_per_s = (total_bytes as f64 / 1_048_576.0) / elapsed;
    let us_per_doc = elapsed * 1e6 / total_docs as f64;

    eprintln!(
        "{{\"tool\":{},\"lang\":\"rust\",\"docs\":{},\"corpus_bytes\":{},\"repeats\":{},\
         \"elapsed_s\":{:.6},\"docs_per_s\":{:.1},\"mb_per_s\":{:.2},\"us_per_doc\":{:.3},\
         \"init_us\":{},\"peak_rss_kb\":{},\"checksum_found\":{}}}",
        json_str(tool),
        docs.len(),
        corpus_bytes,
        repeats,
        elapsed,
        docs_per_s,
        mb_per_s,
        us_per_doc,
        init_us,
        peak_rss_kb(),
        found
    );
}

/// Minimal JSON string escaper (corpus is ASCII; types are identifier-like).
fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}
