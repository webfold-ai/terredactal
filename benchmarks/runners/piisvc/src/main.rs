//! pii-svc (pii-core) runner — deterministic tier: regex + checksum + secrets.
//! NER is compiled out (default-features = false); identity denylist is empty.

use pii_core::{Engine, PassConfig};

fn main() {
    bench_harness::run(
        "pii-svc",
        || {
            Engine::new(
                PassConfig {
                    regex: true,
                    ner: false,
                    identity: false,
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
