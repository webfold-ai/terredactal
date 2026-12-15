//! Song Transformer NER backend (`PII_NER_BACKEND=song`).
//!
//! When the `song-ner` feature is compiled, this module exposes a real `SongNerEngine` that calls
//! the emitted-C song Transformer via FFI, tokenizes input with a `HuggingFace` `tokenizer.json`,
//! and parses JSON output from the generative NER prompt. Without the feature, the type is a
//! zero-cost stub — `from_env` always returns `None` and `scan` always returns an empty vec.
//!
//! # Runtime requirements (when `song-ner` feature is on)
//!
//! ```text
//! PII_NER_BACKEND=song
//! PII_SONG_MODEL=/path/to/blob        # bf16 model blob (from `song adapt` / `song emit`)
//! PII_SONG_LAYOUT=/path/to/layout     # layout file written alongside the blob
//! PII_SONG_TOKENIZER=/path/to/tokenizer.json  # HF tokenizer.json for the model
//! PII_SONG_THREADS=8                  # optional; defaults to 1
//! ```

#![allow(unsafe_code)] // FFI entry points

use crate::merge::Span;
#[cfg(any(test, feature = "song-ner"))]
use crate::ner::normalize_entity;
use anyhow::Result;

// ── Shared helpers (no FFI; compiled for the `song-ner` backend and for the unit tests) ───────────

/// Build the `ChatML` instruction prompt for generative NER (SmolLM2-Instruct format).
#[cfg(any(test, feature = "song-ner"))]
pub(crate) fn build_ner_prompt(text: &str) -> String {
    // SmolLM2 uses ChatML: <|im_start|>role\ncontent<|im_end|>\n
    // BOS = token 1 = <|im_start|>, so encode with add_special_tokens=false.
    format!(
        "<|im_start|>system\n\
         You are a PII extraction assistant. Output only valid JSON.<|im_end|>\n\
         <|im_start|>user\n\
         Extract all PII entities. Output ONLY JSON:\
         {{\"entities\":[{{\"text\":\"...\",\"entity_type\":\"PERSON|EMAIL|ADDRESS|ORG|PHONE_NUMBER|CREDIT_CARD|SSN|IP_ADDRESS\",\
         \"start\":N,\"end\":N}}]}}\n\n\
         Text: {text}<|im_end|>\n\
         <|im_start|>assistant\n"
    )
}

/// Parse the JSON emitted by the NER model into `Span` values against `original_text`.
///
/// Tolerates:
/// - Garbage prefix before the opening `{` (model preamble / "Sure, here is…").
/// - Truncated or invalid JSON → empty vec (graceful degradation).
/// - Offsets that are well-formed but slightly off (`start < end <= len`, yet the slice is not the
///   entity's `text`): the span is relocated to the occurrence of `text` nearest to `start`.
///
/// Drops, without relocating:
/// - An entity with a missing/non-integer `start` or `end`, an inverted or zero-length range, or an
///   `end` past the text. Those are not "slightly off" offsets, they are a malformed entity, and a
///   substring search on `text` alone could land on any unrelated occurrence of a common word.
/// - An entity whose `text` is empty or does not occur in `original_text`.
#[cfg(any(test, feature = "song-ner"))]
#[allow(clippy::unnecessary_wraps)] // the `song-ner` caller returns this straight out of `scan`
pub(crate) fn parse_ner_json(raw: &str, original_text: &str) -> Result<Vec<Span>> {
    let Some(json) = raw.find('{').and_then(|i| raw.get(i..)) else {
        return Ok(Vec::new());
    };
    // Truncated output may not close the outer object; serde_json requires valid JSON, so any
    // parse error yields an empty result.
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Ok(Vec::new());
    };
    let Some(entities) = v.get("entities").and_then(|e| e.as_array()) else {
        return Ok(Vec::new());
    };
    let text_len = original_text.len();
    let offset = |ent: &serde_json::Value, key: &str| -> Option<usize> {
        ent.get(key)
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
    };
    let mut spans = Vec::new();
    for ent in entities {
        let Some(t) = ent.get("entity_type").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(etxt) = ent.get("text").and_then(|v| v.as_str()) else {
            continue;
        };
        if etxt.is_empty() {
            continue;
        }
        // Both offsets must be present and describe a real range inside the text.
        let (Some(s), Some(e)) = (offset(ent, "start"), offset(ent, "end")) else {
            continue;
        };
        if s >= e || e > text_len {
            continue;
        }
        // Prefer the model's offsets if they locate the entity text exactly. Fine-tuned models
        // often produce slightly off offsets, so otherwise fall back to the occurrence of the
        // `text` field closest to the predicted start.
        let span = if original_text.get(s..e) == Some(etxt) {
            Some((s, e))
        } else {
            find_span_in_text(original_text, etxt, s)
        };
        if let Some((s, e)) = span {
            spans.push(Span::owned(normalize_entity(t), s, e, 0.7));
        }
    }
    Ok(spans)
}

/// Find the byte span of `needle` in `haystack`, preferring the occurrence closest to `hint`.
#[cfg(any(test, feature = "song-ner"))]
fn find_span_in_text(haystack: &str, needle: &str, hint: usize) -> Option<(usize, usize)> {
    // Step past each hit by its first character, not by one byte: `abs + 1` can land inside a
    // multi-byte character and slicing there panics.
    let step = needle.chars().next().map_or(1, char::len_utf8);
    let mut best: Option<(usize, usize)> = None;
    let mut best_dist = usize::MAX;
    let mut start = 0;
    while let Some(pos) = haystack.get(start..).and_then(|rest| rest.find(needle)) {
        let abs = start + pos;
        let dist = abs.abs_diff(hint);
        if dist < best_dist {
            best_dist = dist;
            best = Some((abs, abs + needle.len()));
        }
        start = abs + step;
    }
    best
}

// ── Real implementation (song-ner feature) ────────────────────────────────────────────────────────

#[cfg(feature = "song-ner")]
mod inner {
    use super::{build_ner_prompt, parse_ner_json, Span};
    use anyhow::{bail, Context, Result};
    use std::ffi::CString;
    use std::os::raw::{c_double, c_int};
    use std::path::PathBuf;
    use tokenizers::Tokenizer;

    // ── FFI ──────────────────────────────────────────────────────────────────────────────────────

    extern "C" {
        fn song_init(layout_path: *const i8, blob_path: *const i8, n_threads: c_int);
        /// Prime the KV cache with prompt tokens; returns the first generated token
        /// (argmax of the logits from the last prime step).
        fn song_prime(token_ids: *const c_int, n: c_int) -> c_int;
        /// One autoregressive step at `pos`. Returns the greedy next token.
        fn song_decode_one(
            tok: c_int,
            pos: c_int,
            vocab_size: c_int,
            logits_out: *mut c_double,
        ) -> c_int;
        fn song_free();
    }

    // ── Engine ────────────────────────────────────────────────────────────────────────────────────

    const MAX_DECODE: usize = 512;

    pub struct SongNerEngine {
        vocab_size: c_int,
        tokenizer: Tokenizer,
    }

    impl SongNerEngine {
        pub fn from_env() -> Option<Result<Self>> {
            let blob = match std::env::var("PII_SONG_MODEL") {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("[NER] PII_SONG_MODEL missing: {e}");
                    return None;
                }
            };
            let layout = match std::env::var("PII_SONG_LAYOUT") {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("[NER] PII_SONG_LAYOUT missing: {e}");
                    return None;
                }
            };
            tracing::debug!("[NER] loading blob={blob:?} layout={layout:?}");
            let result = Self::load(&blob, &layout);
            if let Err(ref e) = result {
                tracing::warn!("[NER] load failed: {e}");
            }
            Some(result)
        }

        pub fn load(blob: impl Into<PathBuf>, layout: impl Into<PathBuf>) -> Result<Self> {
            let blob = blob.into();
            let layout = layout.into();
            if !blob.exists() {
                bail!("PII_SONG_MODEL path not found: {}", blob.display());
            }
            if !layout.exists() {
                bail!("PII_SONG_LAYOUT path not found: {}", layout.display());
            }

            let tok_path = std::env::var("PII_SONG_TOKENIZER").context(
                "PII_SONG_TOKENIZER must point to tokenizer.json when PII_NER_BACKEND=song",
            )?;
            let tokenizer = Tokenizer::from_file(&tok_path)
                .map_err(|e| anyhow::anyhow!("load tokenizer from {tok_path}: {e}"))?;

            let threads: c_int = std::env::var("PII_SONG_THREADS")
                .ok()
                .and_then(|s| s.trim().parse().ok())
                .unwrap_or(8); // 8 = P-core count on i9-14900KF; peaks at ~195 t/s BF16.

            // Layout first line (from writeLayout): "H L NH NKV HD DFF VOC theta eps"
            // No "cfg" prefix — field indices: [0]=H [1]=L [2]=NH [3]=NKV [4]=HD [5]=DFF [6]=VOC
            let layout_text = std::fs::read_to_string(&layout)
                .with_context(|| format!("read layout {}", layout.display()))?;
            let voc: c_int = layout_text
                .split_ascii_whitespace()
                .nth(6)
                .and_then(|s| s.parse().ok())
                .context("could not parse VOC from layout file (whitespace field 6)")?;

            let c_layout = CString::new(layout.to_string_lossy().as_bytes())
                .context("layout path contains null byte")?;
            let c_blob = CString::new(blob.to_string_lossy().as_bytes())
                .context("blob path contains null byte")?;
            tracing::debug!("[song_init] layout={layout:?} blob={blob:?} threads={threads}");
            unsafe { song_init(c_layout.as_ptr(), c_blob.as_ptr(), threads) };
            tracing::debug!("[song_init] done");

            Ok(SongNerEngine {
                vocab_size: voc,
                tokenizer,
            })
        }

        pub fn scan(&self, text: &str) -> Result<Vec<Span>> {
            // EOS token for SmolLM2-Instruct: <|im_end|> = token 2.
            const EOS: c_int = 2;

            let prompt = build_ner_prompt(text);
            let enc = self
                .tokenizer
                .encode(prompt.as_str(), false) // false: BOS already in ChatML template
                .map_err(|e| anyhow::anyhow!("tokenize: {e}"))?;
            // Token ids are bounded by the vocabulary, which is a c_int; the
            // fallback can never trigger and never wraps silently.
            let ids: Vec<c_int> = enc
                .get_ids()
                .iter()
                .map(|&id| c_int::try_from(id).unwrap_or(c_int::MAX))
                .collect();
            let n_prompt = c_int::try_from(ids.len()).unwrap_or(c_int::MAX);

            let generated_ids = unsafe {
                // song_prime returns the first generated token (argmax after the last prime step).
                tracing::debug!("[song_prime] n_prompt={n_prompt}");
                let first_tok = song_prime(ids.as_ptr(), n_prompt);
                tracing::debug!("[song_prime] → {first_tok}");
                let mut tok = first_tok;
                let mut gen: Vec<u32> = vec![u32::try_from(first_tok).unwrap_or(0)];
                if first_tok == EOS {
                    gen.clear();
                } else {
                    for step_idx in 0..MAX_DECODE - 1 {
                        tok = song_decode_one(
                            tok,
                            n_prompt + c_int::try_from(step_idx).unwrap_or(c_int::MAX),
                            self.vocab_size,
                            std::ptr::null_mut(),
                        );
                        if tok == EOS {
                            break;
                        }
                        gen.push(u32::try_from(tok).unwrap_or(0));
                        // Check for JSON completion every 16 tokens.
                        if step_idx % 16 == 15 {
                            if let Ok(partial) = self.tokenizer.decode(&gen, true) {
                                if partial.contains("]}") {
                                    break;
                                }
                            }
                        }
                    }
                }
                gen
            };

            let generated_text = self
                .tokenizer
                .decode(&generated_ids, true)
                .map_err(|e| anyhow::anyhow!("detokenize: {e}"))?;
            if std::env::var("PII_NER_DEBUG").is_ok() {
                tracing::debug!("[NER DEBUG] input: {:?}", &text[..text.len().min(80)]);
                tracing::debug!(
                    "[NER DEBUG] generated ({} tokens): {:?}",
                    generated_ids.len(),
                    &generated_text[..generated_text.len().min(200)]
                );
            }
            parse_ner_json(&generated_text, text)
        }
    }

    impl Drop for SongNerEngine {
        fn drop(&mut self) {
            unsafe { song_free() };
        }
    }
}

// ── Public type (stub or real) ────────────────────────────────────────────────────────────────────

/// The song Transformer NER engine. A zero-cost stub when the `song-ner` feature is off;
/// the real engine when it is on. Always construct via `from_env`.
pub struct SongNerEngine {
    #[cfg(feature = "song-ner")]
    inner: inner::SongNerEngine,
    #[cfg(not(feature = "song-ner"))]
    _priv: (),
}

impl SongNerEngine {
    /// Build from environment variables. Returns `None` if the required env vars are absent,
    /// `Err` if they are set but point to missing files or misconfigured paths.
    /// Always returns `None` when the `song-ner` feature is not enabled.
    pub fn from_env() -> Option<Result<Self>> {
        #[cfg(feature = "song-ner")]
        return inner::SongNerEngine::from_env().map(|r| r.map(|e| SongNerEngine { inner: e }));
        #[cfg(not(feature = "song-ner"))]
        None
    }

    /// Run generative NER on `text`. Always returns an empty vec when the `song-ner` feature is off.
    pub fn scan(&self, text: &str) -> Result<Vec<Span>> {
        #[cfg(feature = "song-ner")]
        return self.inner.scan(text);
        #[cfg(not(feature = "song-ner"))]
        {
            let _ = text;
            Ok(Vec::new())
        }
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    // Helpers -----------------------------------------------------------------

    fn text() -> &'static str {
        "Contact Alice at alice@example.com or call 0400000000."
    }

    fn good_json() -> &'static str {
        r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":8,"end":13},{"text":"alice@example.com","entity_type":"EMAIL","start":17,"end":34}]}"#
    }

    // parse_ner_json — happy path ---------------------------------------------

    #[test]
    fn parses_valid_json() {
        let spans = parse_ner_json(good_json(), text()).unwrap();
        assert_eq!(spans.len(), 2);
        assert_eq!(spans[0].entity_type.as_ref(), "PERSON");
        assert_eq!(spans[0].start, 8);
        assert_eq!(spans[0].end, 13);
        assert_eq!(&text()[8..13], "Alice");
        assert_eq!(spans[1].entity_type.as_ref(), "EMAIL");
    }

    #[test]
    fn strips_garbage_prefix_before_brace() {
        let raw = format!("Sure, here is the JSON you asked for:\n{}", good_json());
        let spans = parse_ner_json(&raw, text()).unwrap();
        assert_eq!(spans.len(), 2);
    }

    #[test]
    fn empty_entities_array_yields_no_spans() {
        let raw = r#"{"entities":[]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty());
    }

    // parse_ner_json — graceful degradation -----------------------------------

    #[test]
    fn no_json_at_all_yields_empty() {
        let spans = parse_ner_json("I could not find any PII in the text.", text()).unwrap();
        assert!(spans.is_empty());
    }

    #[test]
    fn truncated_json_yields_empty() {
        // Model ran out of tokens mid-generation — not valid JSON.
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":8"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty());
    }

    #[test]
    fn missing_entity_type_field_skipped() {
        let raw = r#"{"entities":[{"text":"Alice","start":8,"end":13}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(
            spans.is_empty(),
            "entity without entity_type should be dropped"
        );
    }

    #[test]
    fn missing_start_field_skipped() {
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","end":13}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty());
    }

    #[test]
    fn out_of_bounds_end_dropped() {
        // end (9999) > text.len()
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":8,"end":9999}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty(), "end past text length must be dropped");
    }

    #[test]
    fn start_equals_end_dropped() {
        let raw = r#"{"entities":[{"text":"","entity_type":"PERSON","start":8,"end":8}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty(), "zero-length span must be dropped");
    }

    #[test]
    fn start_after_end_dropped() {
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":13,"end":8}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty(), "inverted span must be dropped");
    }

    // parse_ner_json — offset recovery -----------------------------------------

    #[test]
    fn slightly_off_offsets_relocated_to_text() {
        // Well-formed range (6..11, inside the text) that is two bytes early: "t Alic" != "Alice".
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":6,"end":11}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].start, spans[0].end), (8, 13));
    }

    #[test]
    fn relocation_picks_occurrence_nearest_to_start() {
        let t = "Alice wrote to Alice";
        // Off-by-one near the second occurrence (15..20); must not snap back to 0..5.
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":14,"end":19}]}"#;
        let spans = parse_ner_json(raw, t).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].start, spans[0].end), (15, 20));
    }

    #[test]
    fn off_offsets_with_text_not_in_document_dropped() {
        let raw = r#"{"entities":[{"text":"Bob","entity_type":"PERSON","start":6,"end":11}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        assert!(spans.is_empty(), "hallucinated entity text must be dropped");
    }

    #[test]
    fn relocation_does_not_panic_on_multibyte_needle() {
        // "é" is two bytes; stepping one byte past a hit would slice mid-character.
        let t = "éé é";
        let raw = r#"{"entities":[{"text":"é","entity_type":"PERSON","start":4,"end":6}]}"#;
        let spans = parse_ner_json(raw, t).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!((spans[0].start, spans[0].end), (5, 7));
        assert_eq!(find_span_in_text(t, "é", 0), Some((0, 2)));
    }

    #[test]
    fn valid_and_invalid_entities_mixed() {
        // One good, one with end out-of-range.
        let t = text();
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":8,"end":13},{"text":"X","entity_type":"PERSON","start":0,"end":99999}]}"#.to_string();
        let spans = parse_ner_json(&raw, t).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(spans[0].start, 8);
    }

    // Entity type normalisation -----------------------------------------------

    #[test]
    fn entity_type_normalised_to_upper_snake() {
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"person","start":8,"end":13}]}"#;
        let spans = parse_ner_json(raw, text()).unwrap();
        // normalize_entity should upper-case it
        assert!(
            spans[0]
                .entity_type
                .chars()
                .all(|c| c.is_uppercase() || c == '_'),
            "entity_type should be normalised to UPPER_SNAKE, got {:?}",
            spans[0].entity_type
        );
    }

    // Byte-offset correctness with multi-byte UTF-8 ---------------------------

    #[test]
    fn byte_offsets_correct_with_multibyte_chars() {
        // "Ré" is 3 bytes (R=1, é=2). The 'A' of 'Alice' is at byte 4.
        let t = "Rémi Alice";
        //        0123 4567 8 9  (byte offsets: R=0, é=1-2, m=3, i=4, ' '=5, A=6, …)
        // "Alice" starts at byte 6, ends at 11.
        let raw = r#"{"entities":[{"text":"Alice","entity_type":"PERSON","start":6,"end":11}]}"#;
        let spans = parse_ner_json(raw, t).unwrap();
        assert_eq!(spans.len(), 1);
        assert_eq!(&t[spans[0].start..spans[0].end], "Alice");
    }

    // Prompt builder ----------------------------------------------------------

    #[test]
    fn prompt_contains_text_and_instruction() {
        let p = build_ner_prompt("Hello world");
        assert!(p.contains("<|im_start|>user"));
        assert!(p.contains("<|im_start|>assistant"));
        assert!(p.contains("Hello world"));
        assert!(p.contains("entities"));
    }

    // Tokenizer round-trip (requires song-ner feature + PII_SONG_TOKENIZER) ---

    #[cfg(feature = "song-ner")]
    mod tokenizer_tests {
        use tokenizers::Tokenizer;

        fn load_tok() -> Option<Tokenizer> {
            let path = std::env::var("PII_SONG_TOKENIZER").ok()?;
            Tokenizer::from_file(&path).ok()
        }

        #[test]
        fn tokenizer_round_trips_ascii() {
            let Some(tok) = load_tok() else { return };
            let text = "Hello, Alice's email is alice@example.com and her SSN is 123-45-6789.";
            let enc = tok.encode(text, false).unwrap();
            let decoded = tok.decode(enc.get_ids(), true).unwrap();
            assert_eq!(decoded, text);
        }

        #[test]
        fn tokenizer_round_trips_utf8() {
            let Some(tok) = load_tok() else { return };
            let text = "Héllo wörld — Ré mi";
            let enc = tok.encode(text, false).unwrap();
            let decoded = tok.decode(enc.get_ids(), true).unwrap();
            assert_eq!(decoded, text);
        }

        #[test]
        fn tokenizer_produces_nonzero_ids() {
            let Some(tok) = load_tok() else { return };
            let enc = tok.encode("Hello world", false).unwrap();
            let ids = enc.get_ids();
            assert!(
                !ids.is_empty(),
                "tokenizer should produce at least one token"
            );
            // vocab IDs should all be < 2^17 (reasonable upper bound for any real tokenizer)
            assert!(
                ids.iter().all(|&id| id < (1 << 17)),
                "token IDs look too large: {ids:?}"
            );
        }

        #[test]
        fn prompt_tokenizes_and_decodes_cleanly() {
            let Some(tok) = load_tok() else { return };
            let prompt = super::super::build_ner_prompt("Alice works at Acme Corp.");
            let enc = tok.encode(prompt.as_str(), true).unwrap();
            let ids = enc.get_ids();
            assert!(
                ids.len() > 10,
                "NER prompt should tokenize to more than 10 tokens"
            );
            let decoded = tok.decode(ids, true).unwrap();
            // After a BPE round-trip the prompt text should survive intact
            assert!(
                decoded.contains("Alice"),
                "decoded prompt should contain the input text"
            );
        }
    }

    // Stub behaviour (default features, no song-ner) --------------------------

    #[test]
    fn from_env_returns_none_without_feature_or_env_vars() {
        // Without PII_SONG_MODEL/PII_SONG_LAYOUT set (and without the feature), must be None.
        // This just exercises the stub path — the real path is covered by the song-ner tests.
        std::env::remove_var("PII_SONG_MODEL");
        std::env::remove_var("PII_SONG_LAYOUT");
        assert!(SongNerEngine::from_env().is_none());
    }
}
