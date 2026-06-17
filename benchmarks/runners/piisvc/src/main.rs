//! pii-svc (pii-core) runner — deterministic tier: regex + checksum + secrets.
//! NER is compiled out (default-features = false); identity denylist is empty.

use pii_core::{Engine, PassConfig};

fn main() {
    // PII_RESONANCE=1 → the one-web suffix-filtration detector (prose model via PII_RESONANCE_PROSE);
    // otherwise the deterministic regex+checksum+secrets tier. Same harness, apples-to-apples.
    let res = std::env::var("PII_RESONANCE").is_ok();
    let tool = if res { "pii-svc-resonance" } else { "pii-svc" };
    bench_harness::run(
        tool,
        move || {
            Engine::new(
                PassConfig {
                    regex: !res,
                    ner: false,
                    identity: false,
                    resonance: res,
                },
                None,
                None,
            )
        },
        |engine: &Engine, text: &str| {
            engine
                .redact(text)
                .findings
                .into_iter()
                .map(|f| (f.start, f.end, f.entity_type))
                .collect()
        },
    );
}
