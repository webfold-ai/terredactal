//! worka-ai/pii runner — default deterministic pipeline (SimpleNlpEngine, no NER).

use pii::nlp::SimpleNlpEngine;
use pii::presets::default_recognizers;
use pii::types::Language;
use pii::{Analyzer, PolicyConfig};

fn main() {
    bench_harness::run(
        "worka",
        || {
            Analyzer::new(
                Box::new(SimpleNlpEngine::default()),
                default_recognizers(),
                Vec::new(),
                PolicyConfig::default(),
            )
        },
        |analyzer: &Analyzer, text: &str| {
            let lang = Language::from("en");
            match analyzer.analyze(text, &lang) {
                Ok(res) => res
                    .entities
                    .into_iter()
                    .map(|d| (d.start, d.end, d.entity_type.as_str().to_string()))
                    .collect(),
                Err(_) => Vec::new(),
            }
        },
    );
}
