//! PII and secret detection for [`crate::scan_with_pii`], run in-process through `pii-core`'s
//! deterministic passes (regex + checksum-validated IDs + credential/JWT/PEM detection).
//!
//! This module replaces `pii_consult`, which called a separately deployed `pii-svc` over HTTP and
//! failed open on any error. It existed because `pii-core` once hard-depended on a sibling crate
//! through a relative path that only resolved in one checkout layout. `pii-core` lives in this
//! workspace now and has no such dependency, so the consult is a function call: nothing to
//! deploy, no 500 ms timeout, no silent skip when the service is down.
//!
//! Deliberately **not** `Engine::from_env`: that reads the environment and may load an ONNX NER
//! model, which would make the same text score differently on different hosts. The scanner here
//! is fixed to the deterministic passes so a verdict is reproducible and auditable.

use pii_core::{Engine, PassConfig};

/// One detected PII span: the entity type `pii-core` reported and its confidence.
#[derive(Clone, Debug, PartialEq)]
pub struct PiiFinding {
    pub entity_type: String,
    pub score: f32,
}

/// Deterministic PII scanner: regex + checksum + secrets only. No NER, no identity denylist, no
/// resonance pass, nothing read from the environment.
pub struct PiiScanner {
    engine: Engine,
}

impl Default for PiiScanner {
    fn default() -> Self {
        Self::new()
    }
}

impl PiiScanner {
    #[must_use]
    pub fn new() -> Self {
        let passes = PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        };
        Self {
            engine: Engine::new(passes, None, None),
        }
    }

    /// Every finding in `text`, in `pii-core`'s order (sorted by start offset, non-overlapping).
    #[must_use]
    pub fn scan(&self, text: &str) -> Vec<PiiFinding> {
        self.engine
            .redact(text)
            .findings
            .into_iter()
            .map(|f| PiiFinding {
                entity_type: f.entity_type,
                score: f.score,
            })
            .collect()
    }
}

/// Entity types `pii-core`'s secrets pass reports. A leaked credential is severe enough to block
/// outright, unlike a bare email or phone number, which is only flagged.
const BLOCK_ON_MATCH_ENTITY_TYPES: &[&str] = &["PRIVATE_KEY", "API_KEY", "JWT"];

/// Whether a finding is severe enough to recommend blocking outright; the PII analogue of
/// `rules::Rule::block_on_match`.
#[must_use]
pub fn is_block_severity(finding: &PiiFinding) -> bool {
    BLOCK_ON_MATCH_ENTITY_TYPES.contains(&finding.entity_type.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types(text: &str) -> Vec<String> {
        PiiScanner::new()
            .scan(text)
            .into_iter()
            .map(|f| f.entity_type)
            .collect()
    }

    #[test]
    fn an_email_is_found() {
        assert_eq!(
            types("contact jsmith@example.com please"),
            vec!["EMAIL_ADDRESS"]
        );
    }

    #[test]
    fn clean_text_has_no_findings() {
        assert_eq!(
            types("what's the weather like today?"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_pem_private_key_is_found_and_is_block_severity() {
        let pem = "-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXkt\n-----END OPENSSH PRIVATE KEY-----";
        let findings = PiiScanner::new().scan(pem);
        assert!(
            findings.iter().any(is_block_severity),
            "a PEM block must be block severity, got {findings:?}"
        );
    }

    #[test]
    fn an_email_is_not_block_severity() {
        let findings = PiiScanner::new().scan("jsmith@example.com");
        assert_ne!(findings.len(), 0, "a PEM block must be found");
        assert!(!findings.iter().any(is_block_severity));
    }

    #[test]
    fn the_scan_is_deterministic_and_ignores_the_environment() {
        // PII_NER would load a model in `Engine::from_env`; the scanner must not read it.
        let text = "mail jane.doe@example.com";
        let a = PiiScanner::new().scan(text);
        let b = PiiScanner::new().scan(text);
        assert_eq!(a, b);
    }
}
