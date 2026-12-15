//! terredactal runner for the Presidio head-to-head in `benchmarks/presidio-h2h/`.
//!
//! ```text
//! cargo build --release --locked -p pii-svc --no-default-features --example presidio_h2h
//! presidio_h2h --corpus corpus.jsonl --arm det --out findings.jsonl --sweeps 20
//! presidio_h2h --corpus corpus.jsonl --arm det --first-only
//! ```
//!
//! Reads a JSONL corpus (`{"id": .., "text": ..}` per line), runs the engine over every document
//! and writes one line of findings per document. Offsets are **byte** offsets into the UTF-8 text
//! (the engine's native unit); the scorer converts them to code points.
//!
//! Arms:
//! - `det`: the deterministic sweep only (regex + checksum + credentials + international IDs).
//!   No NER model, no resonance pass, no identity denylist. This is the default offline tier.
//! - `resonance`: the resonance web only (`pii-core::resonance`, the bundled English prose model
//!   unless `PII_RESONANCE_PROSE` is set); every span is emitted as `SECRET`. Same sweep timing as
//!   `det`, so the two tiers' MB/s come from one run.
//! - `ner`: `det` plus the GLiNER-PII pass. Needs a build with the `ner` feature and the model in
//!   the Hugging Face cache; exits 2 with the load error if either is missing.
//!
//! Timing is done here, in-process, around `Engine::redact` only: the corpus is in memory before
//! the clock starts, and nothing is written while it runs.

// A benchmark runner: stdout/stderr are the output.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::io::{BufRead as _, Write as _};
use std::time::Instant;

use anyhow::{bail, Context};
use pii_core::{Engine, NerConfig, NerEngine, PassConfig};
use serde_json::{json, Value};

struct Args {
    corpus: String,
    arm: String,
    out: Option<String>,
    sweeps: usize,
    first_only: bool,
}

fn parse_args() -> anyhow::Result<Args> {
    let mut a = Args {
        corpus: String::new(),
        arm: "det".to_owned(),
        out: None,
        sweeps: 1,
        first_only: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--corpus" => a.corpus = it.next().context("--corpus needs a path")?,
            "--arm" => a.arm = it.next().context("--arm needs det|resonance|ner")?,
            "--out" => a.out = Some(it.next().context("--out needs a path")?),
            "--sweeps" => {
                a.sweeps = it
                    .next()
                    .context("--sweeps needs a count")?
                    .parse()
                    .context("--sweeps is not a number")?;
            }
            "--first-only" => a.first_only = true,
            other => bail!("unknown argument {other:?}"),
        }
    }
    if a.corpus.is_empty() {
        bail!("usage: presidio_h2h --corpus FILE [--arm det|resonance|ner] [--out FILE] [--sweeps N] [--first-only]");
    }
    Ok(a)
}

fn build_engine(arm: &str) -> anyhow::Result<Engine> {
    let det = PassConfig {
        regex: true,
        ner: false,
        identity: false,
        resonance: false,
    };
    match arm {
        "det" => Ok(Engine::new(det, None, None)),
        "resonance" => Ok(Engine::new(
            PassConfig {
                regex: false,
                ner: false,
                identity: false,
                resonance: true,
            },
            None,
            None,
        )),
        "ner" => {
            let ner = NerEngine::load(&NerConfig::from_env()).context("load the GLiNER model")?;
            Ok(Engine::new(
                PassConfig { ner: true, ..det },
                Some(ner),
                None,
            ))
        }
        other => bail!("unknown arm {other:?} (det|resonance|ner)"),
    }
}

fn load_corpus(path: &str, limit: Option<usize>) -> anyhow::Result<Vec<(String, String)>> {
    let file = std::fs::File::open(path).with_context(|| format!("open {path}"))?;
    let mut docs = Vec::new();
    for line in std::io::BufReader::new(file).lines() {
        let line = line.context("read corpus")?;
        if line.trim().is_empty() {
            continue;
        }
        let v: Value = serde_json::from_str(&line).context("corpus line is not JSON")?;
        let id = v["id"]
            .as_str()
            .context("corpus line has no id")?
            .to_owned();
        let text = v["text"]
            .as_str()
            .context("corpus line has no text")?
            .to_owned();
        docs.push((id, text));
        if limit.is_some_and(|n| docs.len() >= n) {
            break;
        }
    }
    Ok(docs)
}

/// CPU seconds (user + system, all threads) this process has used, from `/proc/self/stat` (fields 14
/// and 15, in clock ticks of 1/100 s on Linux). `None` where `/proc` is not available.
fn cpu_seconds() -> Option<f64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // fields after the command name (which may contain spaces) start at index 3
    let rest = stat.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    let (u, s): (f64, f64) = (f.get(11)?.parse().ok()?, f.get(12)?.parse().ok()?);
    Some((u + s) / 100.0)
}

/// The 1-minute load average, so a result can say how busy the machine was.
fn loadavg() -> Option<f64> {
    std::fs::read_to_string("/proc/loadavg")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn findings_json(engine: &Engine, text: &str) -> Vec<Value> {
    engine
        .redact(text)
        .findings
        .into_iter()
        .map(|f| json!({"type": f.entity_type, "start": f.start, "end": f.end, "score": f.score}))
        .collect()
}

fn main() -> anyhow::Result<()> {
    let args = parse_args()?;

    if args.first_only {
        // Cold start: engine construction plus one document, then a marker line. The harness
        // measures from spawn to this line.
        let docs = load_corpus(&args.corpus, Some(1))?;
        let engine = match build_engine(&args.arm) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("presidio_h2h: arm {:?} unavailable: {e:#}", args.arm);
                std::process::exit(2);
            }
        };
        let (_, text) = docs.first().context("corpus is empty")?;
        let n = findings_json(&engine, text).len();
        println!("FIRST_RESULT {n}");
        std::io::stdout().flush().context("flush stdout")?;
        return Ok(());
    }

    let docs = load_corpus(&args.corpus, None)?;
    let bytes: usize = docs.iter().map(|(_, t)| t.len()).sum();

    let t0 = Instant::now();
    let engine = match build_engine(&args.arm) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("presidio_h2h: arm {:?} unavailable: {e:#}", args.arm);
            std::process::exit(2);
        }
    };
    let init_s = t0.elapsed().as_secs_f64();

    // Untimed pass: produce the findings that get scored (also the warm-up).
    if let Some(out) = &args.out {
        let mut w = std::io::BufWriter::new(
            std::fs::File::create(out).with_context(|| format!("create {out}"))?,
        );
        for (id, text) in &docs {
            let line = json!({"id": id, "findings": findings_json(&engine, text)});
            writeln!(w, "{line}").context("write findings")?;
        }
        w.flush().context("flush findings")?;
    } else {
        for (_, text) in &docs {
            std::hint::black_box(engine.redact(text));
        }
    }

    // Timed sweeps: detection only, nothing written.
    let mut sweep_s = Vec::with_capacity(args.sweeps);
    let mut sweep_cpu_s = Vec::with_capacity(args.sweeps);
    let mut total_findings = 0usize;
    let load_before = loadavg();
    for _ in 0..args.sweeps {
        let cpu0 = cpu_seconds();
        let t = Instant::now();
        for (_, text) in &docs {
            total_findings += std::hint::black_box(engine.redact(text)).findings.len();
        }
        sweep_s.push(t.elapsed().as_secs_f64());
        if let (Some(a), Some(b)) = (cpu0, cpu_seconds()) {
            sweep_cpu_s.push(b - a);
        }
    }

    let stats = json!({
        "arm": args.arm,
        "docs": docs.len(),
        "bytes": bytes,
        "init_s": init_s,
        "sweep_s": sweep_s,
        "sweep_cpu_s": sweep_cpu_s,
        "loadavg_before": load_before,
        "loadavg_after": loadavg(),
        "ner_threads_env": std::env::var("PII_NER_THREADS").ok(),
        "findings_per_sweep": total_findings.checked_div(args.sweeps).unwrap_or(0),
        "ner_active": engine.ner_active(),
    });
    println!("STATS {stats}");
    Ok(())
}
