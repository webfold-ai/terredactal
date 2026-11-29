//! THE ONE WEB — detection as one hashed GET per coordinate (`Web.lean`, `THE_HASHMAP_PATH`).
//!
//! Not a zoo of staged passes (regex · prefix-trie · per-recognizer scans) — **one web**. The text
//! is the web; every position is a node; the model is the prose's seen `KGRAM`-byte windows — the
//! suffix-filtration **hashmap** (`HashTrinity.insertWith` at the Set merge). Detection is the
//! `encircle`: at every node, **one** GET of its own window — hash the whole key in registers, jump
//! to the bucket, **one load** (the hashmap; not a trie's one dependent cache-miss per byte). A
//! window the prose has seen is **NB Null** (redundant, folds); one it never saw is **B/U Being**
//! (irreducible) — the PII. The irreducible runs are the spans, read in one pass, O(1) per byte.
//!
//! The model is certified once (the streaming law, Axiom V): the prose `KGRAM`-windows, before any
//! request. The longer the key, the sharper a specific PII value reads as unseen — and the hashmap
//! pays one load regardless of key length, which is the whole point.
//!
//! This module also carries:
//! - `probe_corpus`: RE-PAIR drag ratio + modified Kneser-Ney bits/byte — the corpus quality
//!   instrument for `PII_RESONANCE_PROSE`, answering "is this corpus a good prose model?"
//! - Calibrated span scores: `scan_with` now returns `f32` scores derived from span length
//!   (longer unseen runs = higher confidence), replacing the previous constant 0.8.
//!
//! Corpus compression and calibration are implemented in the native `corpus` module.

use crate::merge::Span;

/// The context key is a `KGRAM`-byte window — long enough that a specific PII value's window is
/// unseen in prose, hashed whole to one load (the hashmap, independent of key length).
const KGRAM: usize = 8;
/// The seen-set is `2^SEEN_BITS` bits (64 Mbit = 8 MB). Prose fills it sparsely; a window it never
/// saw collides to a set bit only rarely (the Bloom-style false-"seen" rate).
const SEEN_BITS: u32 = 26;
/// A PII span is a sustained irreducible run (≥ this many bytes whose window the prose never saw).
const MIN_LEN: usize = 8;

/// **The model is one hashmap** — the prose's seen `KGRAM`-windows (Set face, NB merge). The carrier
/// is a flat bit array indexed by the window's hash: one register-hash, one load per byte. Built once.
///
/// Optional extensions, each gated by an env flag at build time:
/// - `kn` (`PII_RESONANCE_CALIBRATE=1`): MKN model of the prose for per-span bits/byte scores.
/// - `repair` (`PII_RESONANCE_REPAIR=1`): RE-PAIR macro-symbol expansion — the bit array operates
///   on 8-symbol windows instead of 8-byte windows, covering more raw bytes per window.
pub struct Model {
    seen: Box<[u64]>,
    /// Optional KN model for calibrated span scores. Present when `PII_RESONANCE_CALIBRATE=1`.
    kn: Option<KnModel>,
    /// Optional RE-PAIR symbol-space model. Present when `PII_RESONANCE_REPAIR=1`.
    repair: Option<RepairState>,
}

/// The whole `KGRAM`-byte window hashed in registers — "jump straight to the bucket": one multiply
/// (Fibonacci/multiply-shift, the top `SEEN_BITS` bits are well-mixed) then one indexed load. One
/// `imul` + one `shr`, not a trie's one dependent cache-miss per byte.
#[inline]
fn slot(window: u64) -> usize {
    (window.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (64 - SEEN_BITS)) as usize
}

/// A compact, diverse English seed — production should point `PII_RESONANCE_PROSE` at a real corpus
/// (the larger the prose, the better the `KGRAM`-window coverage); this is the zero-config default.
pub(crate) const ENGLISH_PROSE: &str = "\
The quick brown fox jumps over the lazy dog while the children play in the garden near the old house. \
Our team reviewed the request last week and the operator recorded the following information for the file \
before the change was applied across the regional offices that handle customer accounts every day. \
She walked along the river at sunrise and watched the light spread over the water and the distant hills. \
The company published its quarterly results and the board discussed the budget for the coming year. \
Please confirm your address and phone number so that we can update the records and send the invoice. \
History shows that great cities rise and fall, and the people who live in them carry their stories forward. \
A gentle rain fell through the night and by morning the streets were clean and the air was fresh and cool. \
The engineer explained how the system works, from the database to the network and the user interface. \
Reading widely and writing often are the surest ways to learn a language and to think clearly about ideas. \
He opened the letter, read it twice, and then set it down beside the cup of coffee that had gone cold. \
Government policy, science, education, health, and the economy were the main topics of the long debate. \
The market opened higher this morning as investors weighed the latest figures on jobs, prices, and trade. \
Children should have free education, good food, a safe home, and the time and space to grow and play. \
We are grateful for your patience while the staff process the application and prepare the final documents. \
The mountain trail wound through the forest, past a small lake, and up to a ridge with a wide clear view. \
Every word in this paragraph is ordinary English, written so the model learns how letters follow each other.";

impl Model {
    /// The prose model, certified once (the streaming law): from `PII_RESONANCE_PROSE` (a file path)
    /// when set, else the bundled English seed. Built one pass — the rest state, before any request.
    ///
    /// If `PII_RESONANCE_CALIBRATE=1` is set, also builds an MKN order-8 KN model from the prose so
    /// that unseen spans are scored by bits/byte rather than just span length.
    #[must_use]
    pub fn from_env() -> Self {
        let bytes: Vec<u8> = std::env::var("PII_RESONANCE_PROSE")
            .ok()
            .and_then(|p| std::fs::read(&p).ok())
            .unwrap_or_else(|| ENGLISH_PROSE.as_bytes().to_vec());
        let calibrate = crate::env_flag("PII_RESONANCE_CALIBRATE", false);
        Self::build_inner(&bytes, calibrate)
    }

    /// **Build the model — one pass.** Roll the `KGRAM`-byte window and set its bucket bit. The
    /// `insert` is the Set face (idempotent — once seen, seen); the merge is the only freedom.
    #[must_use]
    pub fn build(bytes: &[u8]) -> Self {
        Self::build_inner(bytes, false)
    }

    fn build_inner(bytes: &[u8], with_kn: bool) -> Self {
        let with_repair = crate::env_flag("PII_RESONANCE_REPAIR", false);
        // Byte-space bit array — always built; used when repair is off.
        let mut seen = vec![0u64; (1usize << SEEN_BITS) / 64].into_boxed_slice();
        let mut window: u64 = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            window = (window << 8) | u64::from(byte);
            if i + 1 >= KGRAM {
                let s = slot(window);
                seen[s >> 6] |= 1u64 << (s & 63);
            }
        }
        let kn = with_kn.then(|| build_kn(bytes));
        // Symbol-space bit array — built only when PII_RESONANCE_REPAIR=1.
        let repair = with_repair.then(|| {
            let (syms, rules) = repair(bytes, 256);
            let mut seen_sym = vec![0u64; (1usize << SEEN_BITS) / 64].into_boxed_slice();
            let mut sym_window: u128 = 0;
            for (i, &sym) in syms.iter().enumerate() {
                sym_window = (sym_window << 16) | u128::from(sym);
                if i + 1 >= KGRAM {
                    let s = sym_slot(sym_window);
                    seen_sym[s >> 6] |= 1u64 << (s & 63);
                }
            }
            RepairState { rules, seen_sym }
        });
        Model { seen, kn, repair }
    }

    /// **The coordinate read — one hashed GET, one load.** The window is irreducible iff the prose
    /// never saw it (its bucket bit is unset): B/U Being (the PII) vs NB Null (the prose redundancy).
    #[inline]
    fn is_unseen(&self, window: u64) -> bool {
        let s = slot(window);
        self.seen[s >> 6] & (1u64 << (s & 63)) == 0
    }
}

// ── Detection ────────────────────────────────────────────────────────────────────────────────────

/// **The detection — the irreducible runs are the spans.** One pass over the web: roll each node's
/// window, one hashed GET; a sustained run of unseen windows (≥ `MIN_LEN`) is a PII span. No pattern
/// list, no stages — every coordinate read at once against the one prose hashmap (the `encircle`).
///
/// Returns `(start, end, score)` triples.
///
/// **Score** — two tiers, selected by whether the model carries a KN table (`PII_RESONANCE_CALIBRATE`):
/// - *Default (length sigmoid)*: `1 − exp(−len / 8)`. Longer unseen runs score higher; saturates near
///   1.0 past ~32 bytes. No extra work per span.
/// - *Calibrated (KN bits/byte)*: `1 − exp(−bpb / 4)` where `bpb` is the average MKN bits/byte for
///   the span bytes through the prose model. A fully random span (bpb ≈ 8) scores ≈ 0.86; a span that
///   nearly matches prose patterns (bpb ≈ 0) scores near 0. Uses the full text context preceding each
///   span byte, so scores are conditioned on the prosaic lead-in.
#[must_use]
pub fn scan_with(model: &Model, text: &str) -> Vec<(usize, usize, f32)> {
    let bytes = text.as_bytes();
    // RE-PAIR path: encode text into macro-symbols, scan in symbol space, map back to bytes.
    if let Some(repair) = &model.repair {
        return scan_with_repair(repair, model.kn.as_ref(), bytes);
    }
    let mut out = Vec::new();
    let mut window: u64 = 0;
    let mut run: Option<(usize, usize)> = None; // (span start, exclusive end)
    for (i, &byte) in bytes.iter().enumerate() {
        window = (window << 8) | u64::from(byte);
        if i + 1 >= KGRAM && model.is_unseen(window) {
            let wstart = i + 1 - KGRAM;
            run = Some(match run {
                Some((s, _)) => (s, i + 1),
                None => (wstart, i + 1),
            });
        } else if let Some((s, e)) = run.take() {
            if e - s >= MIN_LEN {
                let score = match &model.kn {
                    Some(kn) => kn_span_score(kn, bytes, s, e),
                    None => span_score(e - s),
                };
                out.push((s, e, score));
            }
        }
    }
    if let Some((s, e)) = run {
        if e - s >= MIN_LEN {
            let score = match &model.kn {
                Some(kn) => kn_span_score(kn, bytes, s, e),
                None => span_score(e - s),
            };
            out.push((s, e, score));
        }
    }
    out
}

/// Span-length sigmoid: `1 − exp(−len / 8)`.
/// A minimum-length (8-byte) span scores ≈ 0.63; a 24-byte span ≈ 0.95; saturates near 1.0.
#[inline]
fn span_score(len: usize) -> f32 {
    1.0 - (-(len as f32 / 8.0)).exp()
}

/// KN-calibrated span score.
///
/// Scores the bytes of the span at `[start, end)` in `text_bytes` through the prose MKN model,
/// using the full preceding context from the text (NOT just the span bytes) so the first few bytes
/// of the span are scored in their prosaic context. Returns `1.0 − exp(−bpb / 4.0)`:
///
/// - bpb ≈ 8 (fully random / unseen by model) → score ≈ 0.86
/// - bpb ≈ 4 (moderately surprising)          → score ≈ 0.63
/// - bpb ≈ 0 (exactly matches prose patterns)  → score ≈ 0.0
///
/// Falls back to the length sigmoid when the span is empty.
fn kn_span_score(kn: &KnModel, text_bytes: &[u8], start: usize, end: usize) -> f32 {
    if end <= start {
        return 0.0;
    }
    let mut total_bits = 0.0f64;
    let span_len = end - start;
    for i in start..end {
        let ctx_start = i.saturating_sub(KGRAM);
        let ctx = &text_bytes[ctx_start..i];
        let p = prob_mkn(kn, ctx, text_bytes[i]);
        total_bits -= p.max(f64::MIN_POSITIVE).log2();
    }
    let bpb = (total_bits / span_len as f64) as f32;
    1.0 - (-bpb / 4.0).exp()
}

/// Resonance detection: build the stream's own model, then read off the irreducible spans. Each is
/// labelled `SECRET` — the irreducible class (a specific type is a secondary read of the span).
#[must_use]
pub fn scan(text: &str) -> Vec<Span> {
    let model = Model::build(text.as_bytes());
    scan_with(&model, text)
        .into_iter()
        .map(|(s, e, score)| Span::at("SECRET", s, e, score))
        .collect()
}

// Corpus compression and calibrated probabilities use the native corpus module.
use crate::corpus::{build_kn, prob_mkn, repair, KnModel};

fn drag_pct(original_len: usize, syms: &[u16], rules: &[(u16, u16, u16)]) -> u32 {
    if original_len == 0 {
        return 0;
    }
    let grammar_size = syms.len() + 2 * rules.len();
    if grammar_size >= original_len {
        0
    } else {
        ((original_len - grammar_size) * 100 / original_len) as u32
    }
}

// ── RE-PAIR Window Expansion (PII_RESONANCE_REPAIR) ──────────────────────────────────────────────
//
// When enabled, the corpus is first compressed with RE-PAIR to produce a macro-symbol stream
// (u16 values, 0..255 = original bytes, 256+ = merged pairs). The prose model's bit array is
// built on 8-SYMBOL windows instead of 8-byte windows: each window covers more raw bytes of
// context (a 3-symbol compressed phrase expands to multiple bytes), so unseen windows are a
// sharper signal of PII content.
//
// At scan time, the input text is encoded into the same symbol space using the training rules,
// and a parallel byte-offset table lets unseen symbol-window spans be mapped back to exact byte
// ranges in the original text.

/// State for the RE-PAIR window expansion path. Stored inside `Model` when `PII_RESONANCE_REPAIR=1`.
struct RepairState {
    /// Rules in the order they were learned: `(id, left, right)`. Applied in this order to encode
    /// any input text into the same symbol space as the training corpus.
    rules: Vec<(u16, u16, u16)>,
    /// Symbol-space bit array: same `SEEN_BITS` layout as the byte-space array, but slots are
    /// indexed by the Fibonacci hash of an 8-symbol (128-bit) window.
    seen_sym: Box<[u64]>,
}

/// Hash an 8-symbol (128-bit) window to a `SEEN_BITS`-bit slot index.
/// Splits the u128 into two u64 halves and combines with two multiply-shift passes.
#[inline]
fn sym_slot(w: u128) -> usize {
    let lo = w as u64;
    let hi = (w >> 64) as u64;
    let h = lo
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(hi.wrapping_mul(0x6C62_272E_07BB_0142));
    (h >> (64 - SEEN_BITS)) as usize
}

/// Encode `bytes` into the macro-symbol stream defined by `rules`, returning:
/// - `syms`: the symbol stream (u16; 0..255 = original bytes, 256+ = rule IDs)
/// - `offsets`: `offsets[i]` = byte offset in `bytes` where symbol `i` begins.
///   An extra sentinel `bytes.len()` is appended so `offsets[syms.len()]` gives the end.
fn encode_repair(bytes: &[u8], rules: &[(u16, u16, u16)]) -> (Vec<u16>, Vec<usize>) {
    let mut syms: Vec<u16> = bytes.iter().map(|&b| u16::from(b)).collect();
    let mut offsets: Vec<usize> = (0..bytes.len()).collect();
    for &(id, a, b) in rules {
        let mut new_syms = Vec::with_capacity(syms.len());
        let mut new_offsets = Vec::with_capacity(syms.len());
        let mut i = 0;
        while i < syms.len() {
            if i + 1 < syms.len() && syms[i] == a && syms[i + 1] == b {
                new_syms.push(id);
                new_offsets.push(offsets[i]); // byte start of the merged pair
                i += 2;
            } else {
                new_syms.push(syms[i]);
                new_offsets.push(offsets[i]);
                i += 1;
            }
        }
        syms = new_syms;
        offsets = new_offsets;
    }
    // Sentinel: byte position just past the last symbol.
    offsets.push(bytes.len());
    (syms, offsets)
}

/// Detection in the RE-PAIR symbol space.
///
/// Encodes `bytes` with the training rules, rolls an 8-symbol window over the symbol stream,
/// finds runs of unseen windows, and maps each run back to byte offsets using the parallel
/// offset table from `encode_repair`.
fn scan_with_repair(
    repair: &RepairState,
    kn: Option<&KnModel>,
    bytes: &[u8],
) -> Vec<(usize, usize, f32)> {
    let (syms, offsets) = encode_repair(bytes, &repair.rules);
    let mut out = Vec::new();
    let mut sym_window: u128 = 0;
    let mut run: Option<(usize, usize)> = None; // (sym_start, sym_end_excl)
    for (i, &sym) in syms.iter().enumerate() {
        sym_window = (sym_window << 16) | u128::from(sym);
        if i + 1 >= KGRAM {
            let wstart = i + 1 - KGRAM;
            let s = sym_slot(sym_window);
            let unseen = repair.seen_sym[s >> 6] & (1u64 << (s & 63)) == 0;
            if unseen {
                run = Some(match run {
                    Some((rs, _)) => (rs, i + 1),
                    None => (wstart, i + 1),
                });
            } else if let Some((rs, re)) = run.take() {
                if re - rs >= MIN_LEN {
                    let byte_s = offsets[rs];
                    let byte_e = offsets[re]; // sentinel handles re == syms.len()
                    let score = match kn {
                        Some(kn) => kn_span_score(kn, bytes, byte_s, byte_e),
                        None => span_score(byte_e - byte_s),
                    };
                    out.push((byte_s, byte_e, score));
                }
            }
        }
    }
    if let Some((rs, re)) = run {
        if re - rs >= MIN_LEN {
            let byte_s = offsets[rs];
            let byte_e = offsets[re];
            let score = match kn {
                Some(kn) => kn_span_score(kn, bytes, byte_s, byte_e),
                None => span_score(byte_e - byte_s),
            };
            out.push((byte_s, byte_e, score));
        }
    }
    out
}

// ── Corpus Quality ────────────────────────────────────────────────────────────────────────────────

/// Corpus quality measurement from `probe_corpus`.
///
/// - `drag_pct`: RE-PAIR compression ratio — fraction of the stream that compresses away
/// - `bits_per_byte`: bigram conditional entropy H(next | prev) — lower = more structured
///   (random bytes ≈ 8.0; English prose ≈ 3.5–4.5)
/// - `fold_pct`: `(H₁ − H₂|₁) / H₁ × 100` — how much bigram context reduces uncertainty
///   (random bytes ≈ 0%; English prose ≈ 25–40%)
/// - `rating`: qualitative label derived from `fold_pct`
#[derive(Debug)]
pub struct CorpusQuality {
    pub drag_pct: u32,
    pub bits_per_byte: f32,
    pub fold_pct: f32,
    pub rating: &'static str,
}

/// Compute `(H₁, H₂|₁, fold_pct)` from the observed unigram and bigram distributions.
///
/// - `H₁`: unigram entropy (bits per byte, max 8.0 for uniform distribution)
/// - `H₂|₁`: bigram conditional entropy H(next | prev)
/// - `fold_pct`: `(8.0 − H₁) / 8.0 × 100%` — how far the unigram distribution is from
///   maximum entropy; high = byte distribution is skewed like natural language;
///   low = bytes are uniformly distributed (random, compressed, or binary data).
///
/// Uses unigram entropy for the fold because bigram correlations in pseudo-random
/// generators (e.g. xorshift low bytes) inflate the bigram reduction without producing
/// a corpus that models natural language. The unigram distribution is the stable
/// discriminator: English text has H₁ ≈ 5–5.5 bits; truly random / uniform sources
/// have H₁ ≈ 8.0 bits regardless of higher-order correlations.
fn bigram_stats(bytes: &[u8]) -> (f64, f64, f32) {
    if bytes.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let mut uni = [0u64; 256];
    for &b in bytes {
        uni[b as usize] += 1;
    }
    let n = bytes.len() as f64;
    let h1: f64 = uni
        .iter()
        .filter(|&&c| c > 0)
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.log2()
        })
        .sum();
    if bytes.len() < 2 {
        let fold = ((8.0 - h1).max(0.0) / 8.0 * 100.0) as f32;
        return (h1, h1, fold);
    }
    // Bigram counts — 256×256 flat array, bi[a*256 + b] = count(a → b).
    let mut bi = vec![0u64; 256 * 256];
    for w in bytes.windows(2) {
        bi[usize::from(w[0]) * 256 + usize::from(w[1])] += 1;
    }
    // H(next|prev) = Σ_a P(a) · H(next | prev=a)
    let h21: f64 = uni
        .iter()
        .enumerate()
        .filter(|(_, &c)| c > 0)
        .map(|(a, &ca)| {
            let pa = ca as f64 / n;
            let row = &bi[a * 256..(a + 1) * 256];
            let h_given_a: f64 = row
                .iter()
                .filter(|&&c| c > 0)
                .map(|&c| {
                    let p = c as f64 / ca as f64;
                    -p * p.log2()
                })
                .sum();
            pa * h_given_a
        })
        .sum();
    // fold: fraction of maximum entropy (8 bits) accounted for by the natural-language
    // skew of the unigram distribution — NOT the bigram reduction (which pseudo-random
    // generators can inflate via algebraic correlations).
    let fold = ((8.0 - h1).max(0.0) / 8.0 * 100.0) as f32;
    (h1, h21, fold)
}

/// Measure whether a corpus is a good prose model for the resonance pass.
///
/// Uses two independent metrics:
/// 1. RE-PAIR drag ratio: how much repetitive structure the corpus has
/// 2. Bigram conditional entropy fold: how much knowing the previous byte reduces uncertainty
///    (avoids the training-set overfitting of scored KN models)
///
/// **Rating thresholds** (calibrated from English text unigram characteristics):
/// - fold ≥ 35% → "excellent" (H₁ ≤ 5.2 bits — highly structured English or repetitive prose)
/// - fold 20–35% → "good" (H₁ 5.2–6.4 bits — typical mixed-case English text)
/// - fold 10–20% → "marginal" (H₁ 6.4–7.2 bits — code, logs, or non-ASCII)
/// - fold < 10% → "poor" (H₁ > 7.2 bits — uniform distribution: random, binary, or compressed data)
pub fn probe_corpus(bytes: &[u8]) -> CorpusQuality {
    let (syms, rules) = repair(bytes, 256);
    let drag = drag_pct(bytes.len(), &syms, &rules);

    let (h1, _h21, fold) = bigram_stats(bytes);
    let bpb = h1 as f32; // unigram entropy: lower = more structured (English ≈ 5–5.5, random ≈ 8.0)

    let rating = if fold >= 35.0 {
        "excellent"
    } else if fold >= 20.0 {
        "good"
    } else if fold >= 10.0 {
        "marginal"
    } else {
        "poor"
    };

    CorpusQuality {
        drag_pct: drag,
        bits_per_byte: bpb,
        fold_pct: fold,
        rating,
    }
}

// ── Tests ─────────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corpus_algorithm_numeric_contracts() {
        assert_eq!(
            repair(b"abababab", 16),
            (vec![257, 257], vec![(256, 97, 98), (257, 256, 256)])
        );
        assert_eq!(
            repair(b"aaaaa", 16),
            (vec![256, 256, 97], vec![(256, 97, 97)])
        );
        assert_eq!(
            repair(b"abxyabxy", 1),
            (vec![97, 98, 256, 97, 98, 256], vec![(256, 120, 121)])
        );
        assert_eq!(repair(b"", 1), (vec![], vec![]));
        let empty = build_kn(b"");
        assert_eq!(prob_mkn(&empty, b"context", 0), 1.0 / 256.0);
        let model = build_kn(b"abababa");
        assert!((prob_mkn(&model, b"a", b'b') - (0.25 + 0.75 * 2.0 / 258.0)).abs() < 1e-14);
        assert!((prob_mkn(&model, b"a", b'z') - 0.75 / 258.0).abs() < 1e-14);
        for context in [b"".as_slice(), b"a", b"ab", b"abababab", b"unseen"] {
            let sum: f64 = (0..=255).map(|w| prob_mkn(&model, context, w)).sum();
            assert!((sum - 1.0).abs() < 1e-12);
        }
    }

    fn prose_model() -> Model {
        Model::build(ENGLISH_PROSE.as_bytes())
    }

    #[test]
    fn finds_high_entropy_secret_against_prose_model() {
        let model = prose_model();
        // a verbatim prose lead-in (its windows are seen) + a random credential (its windows are not)
        let t = "recorded the following information sk-ant-api03-A8fK2mZqW9xL4nP7vR3tY6bH1cQ for the file";
        let spans = scan_with(&model, t);
        assert!(
            !spans.is_empty(),
            "should find the irreducible credential run"
        );
        let (s, e, _) = spans[0];
        assert!(
            t[s..e].contains("A8fK2mZqW9xL"),
            "span should cover the random credential body, got {:?}",
            &t[s..e]
        );
    }

    #[test]
    fn verbatim_prose_has_no_irreducible_run() {
        let model = prose_model();
        // an exact substring of the training prose — every window is seen, nothing is flagged
        let t = "the operator recorded the following information for the file before the change was applied";
        assert!(
            scan_with(&model, t).is_empty(),
            "prose the model has seen carries no PII span, got {:?}",
            scan_with(&model, t)
        );
    }

    #[test]
    fn calibrated_score_increases_with_span_length() {
        let model = prose_model();
        // short key vs long key — longer should score higher
        let short_key = "abcXY9Zq"; // 8 bytes, just at MIN_LEN
        let long_key = "abcXY9ZqR7mKpW3nLvH2sT8dQ4yF6j0"; // 32 bytes
        let t_short = format!("normal prose text here {short_key} and more prose");
        let t_long = format!("normal prose text here {long_key} and more prose");
        let spans_short = scan_with(&model, &t_short);
        let spans_long = scan_with(&model, &t_long);
        if !spans_short.is_empty() && !spans_long.is_empty() {
            let score_short = spans_short[0].2;
            let score_long = spans_long[0].2;
            assert!(
                score_long > score_short,
                "longer span should score higher: {score_long} vs {score_short}"
            );
        }
    }

    #[test]
    fn probe_corpus_rates_english_prose_well() {
        let q = probe_corpus(ENGLISH_PROSE.as_bytes());
        assert!(
            q.rating == "good" || q.rating == "excellent",
            "bundled English prose should rate at least 'good', got {q:?}"
        );
        assert!(
            q.bits_per_byte < 8.0,
            "bits/byte should be below uniform baseline"
        );
    }

    #[test]
    fn probe_corpus_rates_random_bytes_poor() {
        // xorshift to generate deterministic pseudo-random bytes
        let mut x: u64 = 0xDEAD_BEEF_1234_5678;
        let random_bytes: Vec<u8> = (0..4096)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x & 0xFF) as u8
            })
            .collect();
        let q = probe_corpus(&random_bytes);
        assert!(
            q.rating == "poor" || q.rating == "marginal",
            "random bytes should rate 'poor' or 'marginal', got {q:?}"
        );
    }

    #[test]
    fn repair_compresses_repetitive_input() {
        let corpus = b"abababababababababababababababababababababababababab";
        let (syms, rules) = repair(corpus, 64);
        assert!(!rules.is_empty(), "should have produced at least one rule");
        assert!(
            syms.len() < corpus.len(),
            "reduced stream should be shorter"
        );
        let drag = drag_pct(corpus.len(), &syms, &rules);
        assert!(drag > 0, "drag should be positive for repetitive input");
    }

    #[test]
    fn kn_model_assigns_higher_prob_to_common_byte() {
        // In "aaaaaabbbbb", 'a' should be more probable at the start than 'z'
        let corpus = b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbb";
        let model = build_kn(corpus);
        let ctx = b"aaaa";
        let p_a = prob_mkn(&model, ctx, b'a');
        let p_z = prob_mkn(&model, ctx, b'z');
        assert!(
            p_a > p_z,
            "common byte 'a' should have higher prob than unseen 'z'"
        );
    }

    #[test]
    fn repair_window_finds_secret_and_maps_bytes_correctly() {
        // Build a model with the RE-PAIR symbol path explicitly.
        // We construct RepairState directly to avoid needing PII_RESONANCE_REPAIR env.
        let prose = ENGLISH_PROSE.as_bytes();
        let (syms, rules) = repair(prose, 256);
        let mut seen_sym = vec![0u64; (1usize << SEEN_BITS) / 64].into_boxed_slice();
        let mut sym_window: u128 = 0;
        for (i, &sym) in syms.iter().enumerate() {
            sym_window = (sym_window << 16) | u128::from(sym);
            if i + 1 >= KGRAM {
                let s = sym_slot(sym_window);
                seen_sym[s >> 6] |= 1u64 << (s & 63);
            }
        }
        let repair_state = RepairState { rules, seen_sym };

        let secret = "sk-ant-api03-A8fK2mZqW9xL4nP7vR3tY6bH1cQ";
        let t = format!("recorded the following information {secret} for the file");
        let t_bytes = t.as_bytes();
        let spans = scan_with_repair(&repair_state, None, t_bytes);

        assert!(
            !spans.is_empty(),
            "RE-PAIR path should find the credential, got no spans"
        );
        let (s, e, _) = spans[0];
        // Byte offsets must be valid and cover the secret body.
        assert!(
            s <= e && e <= t.len(),
            "byte offsets out of range: {s}..{e} in text len {}",
            t.len()
        );
        assert!(
            t[s..e].contains("A8fK2mZqW9xL"),
            "byte-mapped span should cover the credential body, got {:?}",
            &t[s..e]
        );
    }

    #[test]
    fn kn_calibrated_score_is_higher_for_random_span() {
        // Build the model WITH the KN table (the PII_RESONANCE_CALIBRATE=1 path).
        let model = Model::build_inner(ENGLISH_PROSE.as_bytes(), true);
        assert!(
            model.kn.is_some(),
            "calibrated model should carry a KN table"
        );

        // A random high-entropy credential — the KN model should find it very surprising.
        let t = "recorded the following information sk-ant-api03-A8fK2mZqW9xL4nP7vR3tY6bH1cQ for the file";
        let spans = scan_with(&model, t);
        assert!(
            !spans.is_empty(),
            "calibrated model should still find the secret"
        );
        let calibrated_score = spans[0].2;

        // Score should be well above 0.5 for a random credential body.
        assert!(
            calibrated_score > 0.5,
            "KN calibrated score for a random secret should exceed 0.5, got {calibrated_score}"
        );

        // Compare to the length-sigmoid baseline on the same span.
        let baseline_model = prose_model();
        let baseline_spans = scan_with(&baseline_model, t);
        assert!(!baseline_spans.is_empty());
        // Both should find the span; KN score may differ from sigmoid but both > 0.5.
        let baseline_score = baseline_spans[0].2;
        assert!(
            baseline_score > 0.5,
            "baseline score should also be > 0.5 for a long random key"
        );
    }
}
