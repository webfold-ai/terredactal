//! `pii-core` — the detection/redaction engine behind `pii-svc`.
//!
//! Implements the same contract as the `pademelon-pii-worker` (Cloudflare) so this can be a
//! drop-in self-hosted backend: given `text`, return `redacted_text` (each detected span replaced
//! by `[ENTITY_TYPE]` unless a per-label policy says otherwise) plus `findings` with byte offsets
//! into the *original* text.
//!
//! Detection passes, then [`merge::merge_spans`] (overlaps → longer span wins):
//!  1. **The encircle** ([`detect`]) — ONE bit-array GET per byte (`Substrate/Algebra/Web.lean`,
//!     `THE_HASHMAP_PATH`): a window the prose model certified once is Null (folds), one it never saw
//!     is Being — the PII (`PII = ¬prose`). The unseen runs are the spans; the type is a secondary
//!     read of the few spans (email `@`, Luhn card, dotted-quad IP, PEM banner, provider prefix, else
//!     `SECRET`). No pattern list, no per-byte verify, no second pass — alien-robust by construction
//!     (an unknown provider's key is unseen too). The one knob is the prose model (`PII_RESONANCE_PROSE`).
//!  2. **Identity denylist** ([`identity`]) — operator-supplied literal names/handles
//!     (`PII_IDENTITY_FILE` / `PII_IDENTITY_TERMS`) → `PERSON`/`USERNAME`/`HOST`. score `1.0`.
//!     Empty by default (the service stays generic).
//!  3. **Contextual NER** ([`ner`]) — a GLiNER-PII ONNX model via `gline-rs` (PERSON, ADDRESS,
//!     ORGANIZATION, `DATE_OF_BIRTH`, …). score ≈ `0.6`. Env-gated and fail-soft: if the model can't
//!     be loaded the service keeps running on the encircle alone.
//!
//! The catch-all entry point is [`redact`].

pub mod detect;
pub mod gazetteer;
pub mod hash;
pub mod identity;
pub mod intl;
pub mod merge;
pub mod ner;
pub mod regex_pass;
pub mod resonance;
pub mod types;

pub use detect::{DetectConfig, scan, scan_with_config, scan_with_model, scan_with_model_config};
pub use identity::IdentityList;
pub use merge::{apply, apply_with_policy, merge_spans, LabelPolicy, RedactAction, Span};
pub use ner::{NerConfig, NerEngine};
pub use types::{Finding, RedactRequest, RedactResponse};

/// Which passes to run. Built from the process environment by [`Engine::from_env`].
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)] // a config of independent pass on/off flags
pub struct PassConfig {
    /// Run the deterministic regex+checksum pass. Default `true`.
    pub regex: bool,
    /// Run the contextual NER pass (if an engine is loaded). Default `true`.
    pub ner: bool,
    /// Run the deterministic identity-denylist pass (if a list is loaded). Default `true`.
    pub identity: bool,
    /// Run the streaming **resonance** pass — the suffix-filtration GET ([`resonance`]) that finds
    /// high-entropy secrets with no pattern list (alien-robust, catches unknown providers' keys).
    /// Default `false`: it over-emits on any random token, so it is opt-in (`PII_RESONANCE`).
    pub resonance: bool,
}

impl Default for PassConfig {
    fn default() -> Self {
        Self {
            regex: true,
            ner: true,
            identity: true,
            resonance: false,
        }
    }
}

/// The redaction engine: pass config + an optional (lazily/up-front loaded) NER engine.
///
/// Construct with [`Engine::from_env`] at startup; share it (`Arc<Engine>`) across requests —
/// the NER engine holds an ONNX session and is cheap to `predict` against but not to build.
pub struct Engine {
    passes: PassConfig,
    detect: DetectConfig,
    policy: LabelPolicy,
    ner: Option<NerEngine>,
    identity: Option<IdentityList>,
    resonance: Option<resonance::Model>,
}

impl Engine {
    /// Build from `PassConfig` + an already-loaded NER engine (or `None`) + identity denylist.
    /// Detection and redaction policy default to their standard values.
    #[must_use]
    pub fn new(passes: PassConfig, ner: Option<NerEngine>, identity: Option<IdentityList>) -> Self {
        Self::with_configs(passes, DetectConfig::default(), LabelPolicy::new(), ner, identity)
    }

    /// Build from explicit pass, detection, and redaction-policy configurations.
    #[must_use]
    pub fn with_configs(
        passes: PassConfig,
        detect: DetectConfig,
        policy: LabelPolicy,
        ner: Option<NerEngine>,
        identity: Option<IdentityList>,
    ) -> Self {
        let resonance = passes.resonance.then(resonance::Model::from_env);
        Self {
            passes,
            detect,
            policy,
            ner,
            identity,
            resonance,
        }
    }

    /// Read `PII_REGEX` (default `true`) and `PII_NER` (default `true`); if the NER pass is on,
    /// try to load the GLiNER-PII model per [`NerConfig::from_env`]. A load failure is logged
    /// and degraded to "regex only" — it never errors out of here.
    #[must_use]
    pub fn from_env() -> Self {
        let passes = PassConfig {
            regex: env_flag("PII_REGEX", true),
            ner: env_flag("PII_NER", true),
            identity: env_flag("PII_IDENTITY", true),
            resonance: env_flag("PII_RESONANCE", false),
        };
        let resonance = if passes.resonance {
            tracing::info!("PII resonance pass enabled (suffix-filtration secret detection)");
            Some(resonance::Model::from_env())
        } else {
            None
        };
        let detect = DetectConfig::from_env();
        if detect.repo {
            tracing::info!("PII repo pass enabled");
        } else {
            tracing::info!("PII repo pass disabled by PII_REPO");
        }
        if detect.sensitive {
            tracing::info!("PII sensitive pass enabled");
        } else {
            tracing::info!("PII sensitive pass disabled by PII_SENSITIVE");
        }
        let policy = LabelPolicy::from_env();
        let identity = if passes.identity {
            if let Some(l) = IdentityList::from_env() {
                tracing::info!(
                    groups = l.group_count(),
                    "PII identity-denylist pass enabled"
                );
                Some(l)
            } else {
                tracing::info!("PII identity-denylist pass idle — no terms configured (PII_IDENTITY_FILE / PII_IDENTITY_TERMS)");
                None
            }
        } else {
            None
        };
        let ner = if passes.ner {
            match NerEngine::load(&NerConfig::from_env()) {
                Ok(e) => {
                    tracing::info!("PII NER pass enabled (GLiNER model loaded)");
                    Some(e)
                }
                Err(e) => {
                    tracing::warn!(error = %e, "PII NER pass disabled — model failed to load; continuing with regex+checksum only");
                    None
                }
            }
        } else {
            tracing::info!("PII NER pass disabled by PII_NER");
            None
        };
        Self {
            passes,
            detect,
            policy,
            ner,
            identity,
            resonance,
        }
    }

    /// `true` if the contextual NER pass is active (configured on *and* a model is loaded).
    #[must_use]
    pub fn ner_active(&self) -> bool {
        self.passes.ner && self.ner.is_some()
    }

    /// Run the configured passes over `text`, merge, and produce the redacted string + findings,
    /// applying a per-request `LabelPolicy` instead of the engine's default policy.
    #[must_use]
    pub fn redact_with_policy(&self, text: &str, policy: &LabelPolicy) -> RedactResponse {
        self.redact_internal(text, policy)
    }

    /// Run the configured passes over `text`, merge, and produce the redacted string + findings.
    /// Never errors: a NER prediction hiccup is logged and we fall back to whatever regex found.
    #[must_use]
    pub fn redact(&self, text: &str) -> RedactResponse {
        self.redact_internal(text, &self.policy)
    }

    fn redact_internal(&self, text: &str, policy: &LabelPolicy) -> RedactResponse {
        if text.is_empty() {
            return RedactResponse {
                redacted_text: String::new(),
                findings: Vec::new(),
            };
        }
        let mut spans: Vec<Span> = Vec::new();
        if self.passes.regex {
            // the deterministic detection web sweep ([`detect`]): regex-shape + checksum collapsed to
            // one membership pass (the type is read off the checksum, not learned), with the encircle
            // (`PII = ¬prose`) for unknown high-entropy secrets — plus the gazetteer NER ([`gazetteer`])
            // for names/addresses by membership. All hashmaps, all deterministic, F1 0.854 / P 1.000.
            spans.extend(detect::scan_with_config(text, &self.detect));
            spans.extend(gazetteer::scan(text));
        }
        if self.passes.identity {
            if let Some(idl) = &self.identity {
                spans.extend(idl.scan(text));
            }
        }
        if let Some(model) = &self.resonance {
            // the suffix-filtration GET: high-entropy spans the patterns miss (unknown secrets).
            spans.extend(
                resonance::scan_with(model, text)
                    .into_iter()
                    .map(|(s, e)| Span::at("SECRET", s, e, 0.8)),
            );
        }
        if self.passes.ner {
            if let Some(ner) = &self.ner {
                match ner.scan(text) {
                    Ok(mut s) => spans.append(&mut s),
                    Err(e) => {
                        tracing::warn!(error = %e, "NER pass failed; continuing with regex findings");
                    }
                }
            }
        }
        let merged = merge_spans(spans, text.len());
        let redacted_text = apply_with_policy(text, &merged, policy);
        let findings = merged
            .into_iter()
            .map(|s| Finding {
                entity_type: s.entity_type.into_owned(),
                start: s.start,
                end: s.end,
                score: s.score,
            })
            .collect();
        RedactResponse {
            redacted_text,
            findings,
        }
    }
}

/// One-shot convenience: build an [`Engine::from_env`] and [`Engine::redact`]. Builds the engine
/// (and may load the model) every call — fine for tests/CLI, not for a server hot path.
#[must_use]
pub fn redact(text: &str) -> RedactResponse {
    Engine::from_env().redact(text)
}

/// `true`/`false`/`1`/`0`/`yes`/`no` (case-insensitive) from env var `key`, else `default`.
pub(crate) fn env_flag(key: &str, default: bool) -> bool {
    match std::env::var(key) {
        Ok(v) => matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
        Err(_) => default,
    }
}

#[cfg(test)]
mod resonance_pass_tests {
    use super::*;

    /// The deterministic pass IS the encircle (`PII = ¬prose`): it catches a high-entropy secret with
    /// an **unknown** prefix — one no provider list contains — by default, with no opt-in resonance
    /// pass. Alien-robustness is the detector, not an add-on: the complement of the prose model.
    #[test]
    fn encircle_catches_unknown_prefix_secret() {
        let cfg = PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        };
        let unknown_key = "zztok-9Qf2KpW7xN4mB1vR8cL3yH6dG0aJ5sT"; // no provider prefix anywhere
                                                                    // verbatim prose lead-in (windows the bundled model has seen) around the unknown key
        let text = format!(
            "the operator recorded the following information for the file {unknown_key} before the change was applied"
        );

        let engine = Engine::new(cfg, None, None);
        let hits = engine.redact(&text).findings;
        assert!(
            hits.iter()
                .any(|f| f.entity_type == "SECRET" && text[f.start..f.end].contains("9Qf2KpW7xN")),
            "the encircle should flag the unknown high-entropy secret with no prefix list, got {hits:?}"
        );
    }
}

#[cfg(test)]
mod config_policy_tests {
    use super::*;

    #[test]
    fn label_policy_can_show_or_redact() {
        let cfg = PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        };
        let mut policy = LabelPolicy::new();
        policy.set("PERSON", RedactAction::Show);
        let engine = Engine::with_configs(cfg, DetectConfig::default(), policy, None, None);
        let text = "Contact Aiden Park at 415-555-0123";
        let resp = engine.redact(text);
        assert_eq!(resp.redacted_text, "Contact Aiden Park at [PHONE_NUMBER]");
    }

    #[test]
    fn detect_config_can_disable_repo_pass() {
        let cfg = PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        };
        let mut detect = DetectConfig::default();
        detect.repo = false;
        let engine = Engine::with_configs(cfg, detect, LabelPolicy::new(), None, None);
        let text = "Cursor | src/index.ts — kepler-labs/timer-service";
        let resp = engine.redact(text);
        // With repo disabled, kepler-labs/timer-service is missed so the text stays unchanged.
        assert_eq!(resp.redacted_text, text);
    }

    #[test]
    fn detect_config_custom_sensitive_words() {
        let cfg = PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        };
        let mut detect = DetectConfig::default();
        detect.sensitive_words.push("warfarin".to_string());
        let engine = Engine::with_configs(cfg, detect, LabelPolicy::new(), None, None);
        let text = "Patient takes warfarin 5mg";
        let resp = engine.redact(text);
        assert!(
            resp.redacted_text.contains("[SENSITIVE]"),
            "custom keyword should be redacted: {}",
            resp.redacted_text
        );
    }

    #[test]
    fn label_policy_from_map() {
        let mut map = std::collections::HashMap::new();
        map.insert("PERSON".to_string(), "show".to_string());
        map.insert("ID".to_string(), "redact".to_string());
        map.insert("SECRET".to_string(), "unknown".to_string()); // ignored
        let policy = LabelPolicy::from_map(&map);
        assert_eq!(policy.action("PERSON"), RedactAction::Show);
        assert_eq!(policy.action("ID"), RedactAction::Redact);
        assert_eq!(policy.action("SECRET"), RedactAction::Redact);
    }

    #[test]
    fn engine_redact_with_request_policy() {
        let cfg = PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        };
        let engine = Engine::new(cfg, None, None);
        let mut map = std::collections::HashMap::new();
        map.insert("PERSON".to_string(), "show".to_string());
        let policy = LabelPolicy::from_map(&map);
        let text = "Aiden Park at 415-555-0123";
        let resp = engine.redact_with_policy(text, &policy);
        assert_eq!(resp.redacted_text, "Aiden Park at [PHONE_NUMBER]");
    }
}
