//! kadir/cloakrs runner — default registry, US locale (covers Universal + US).

use cloakrs_core::Locale;
use cloakrs_locales::default_registry;

fn main() {
    bench_harness::run(
        "cloakrs",
        || {
            default_registry()
                .into_scanner_builder()
                .locale(Locale::US)
                .build()
                .expect("build cloakrs scanner")
        },
        |scanner, text: &str| match scanner.scan(text) {
            Ok(res) => res
                .findings
                .into_iter()
                .map(|f| (f.span.start, f.span.end, format!("{:?}", f.entity_type)))
                .collect(),
            Err(_) => Vec::new(),
        },
    );
}
