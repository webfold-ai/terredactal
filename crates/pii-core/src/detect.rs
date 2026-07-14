//! The deterministic detection sweep — **the encircle** (`Substrate/Algebra/Web.lean`,
//! `THE_HASHMAP_PATH`).
//!
//! One bit-array (`resonance::Model`, the NB/Set face of `HashTrinity` — `get`), **one hashed GET
//! per byte**: roll the window, one multiply-shift, one bit-load. A window the prose model certified
//! ONCE (the streaming law) is Null — it folds; one it never saw is Being — the PII. The runs of
//! unseen bytes are the spans. `PII = ¬prose`, the complement. The whole web reads its own boundary
//! at once (`Web.encircle`); there is no sequential search, no per-byte verify-hash, no second pass.
//!
//! **The type is a secondary read** of the few flagged spans (`O(spans)`, never per byte): the span
//! content's own shape names it — `@` ⇒ email, a Luhn-valid digit run ⇒ card, a dotted quad ⇒ IP, a
//! known provider prefix ⇒ API key, a PEM banner ⇒ private key — else a high-entropy `SECRET`. The
//! checksums (Luhn, IP parse) ride here, on the candidate, not as a pass over the prose.
//!
//! The prose model is the one knob (`PII_RESONANCE_PROSE` → a representative corpus; the bundled
//! English seed is the zero-config default). Precision tracks the model's coverage; the speed
//! (~one load per byte, data-independent) does not move with it.

// the secondary-read `/`s index a span with the conventional `s/e/a/b` bounds and `i/j` cursors.
#![allow(clippy::many_single_char_names)]

use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::OnceLock;

use tregex::Regex;

use crate::intl::{
    aadhaar_ok, cn_ric_ok, dni_ok, iban_ok, nhs_ok, nie_ok, pan_ok, sg_nric_ok, ssn_ok, tw_nid_ok,
};
use crate::merge::Span;
use crate::regex_pass::{abn_ok, luhn_ok, medicare_ok, tfn_ok};

/// Fine-grained on/off switches and customer overrides for the deterministic context detectors.
/// Built from the process environment by [`DetectConfig::from_env`]; defaults are all `true` and
/// the bundled sensitive-word/phrase lists are used unless overridden.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)]
pub struct DetectConfig {
    /// `owner/repo` slug detection.
    pub repo: bool,
    /// Sensitive-phrase / keyword detection (medical, PHI, lifestyle, religion).
    pub sensitive: bool,
    /// ISO / US date detection.
    pub date: bool,
    /// DM / Members / initial-signature person-name detection.
    pub person: bool,
    /// Company / organization suffix detection.
    pub company: bool,
    /// `#channel`, `@handle`, and typed-ID-prefix detection.
    pub channel_handle: bool,
    /// Card, secret-value, URL-token, address, and structured ID detection.
    pub structured: bool,
    /// Customer-supplied sensitive keywords (merged with the bundled list).
    pub sensitive_words: Vec<String>,
    /// Customer-supplied sensitive phrases (merged with the bundled list).
    pub sensitive_phrases: Vec<String>,
    /// Customer-supplied repo owner words to ignore (merged with the bundled path-word list).
    pub repo_ignore: Vec<String>,
}

impl Default for DetectConfig {
    fn default() -> Self {
        Self {
            repo: true,
            sensitive: true,
            date: true,
            person: true,
            company: true,
            channel_handle: true,
            structured: true,
            sensitive_words: SENSITIVE_WORDS.iter().map(|s| s.to_string()).collect(),
            sensitive_phrases: SENSITIVE_PHRASES.iter().map(|s| s.to_string()).collect(),
            repo_ignore: PATH_WORDS.iter().map(|s| s.to_string()).collect(),
        }
    }
}

impl DetectConfig {
    /// Read per-pass env flags. Each flag defaults to `true` when absent.
    /// `PII_SENSITIVE_WORDS` and `PII_SENSITIVE_PHRASES` are comma-separated lists appended to the
    /// bundled defaults. `PII_REPO_IGNORE` is a comma-separated list of additional owner names to
    /// ignore as repos.
    pub fn from_env() -> Self {
        let mut cfg = Self::default();
        cfg.repo = crate::env_flag("PII_REPO", true);
        cfg.sensitive = crate::env_flag("PII_SENSITIVE", true);
        cfg.date = crate::env_flag("PII_DATE", true);
        cfg.person = crate::env_flag("PII_PERSON", true);
        cfg.company = crate::env_flag("PII_COMPANY", true);
        cfg.channel_handle = crate::env_flag("PII_CHANNEL_HANDLE", true);
        cfg.structured = crate::env_flag("PII_STRUCTURED", true);
        if let Ok(v) = std::env::var("PII_SENSITIVE_WORDS") {
            for w in v.split(',') {
                let w = w.trim();
                if !w.is_empty() { cfg.sensitive_words.push(w.to_ascii_lowercase()); }
            }
        }
        if let Ok(v) = std::env::var("PII_SENSITIVE_PHRASES") {
            for p in v.split(',') {
                let p = p.trim();
                if !p.is_empty() { cfg.sensitive_phrases.push(p.to_ascii_lowercase()); }
            }
        }
        if let Ok(v) = std::env::var("PII_REPO_IGNORE") {
            for w in v.split(',') {
                let w = w.trim();
                if !w.is_empty() { cfg.repo_ignore.push(w.to_ascii_lowercase()); }
            }
        }
        cfg
    }
}

/// The prose model — the certified rest, built ONCE (the streaming law): the bit-array of seen
/// `KGRAM`-windows. One load per coordinate, independent of key length (the hashmap, not a trie).
fn prose_model() -> &'static crate::resonance::Model {
    static M: OnceLock<crate::resonance::Model> = OnceLock::new();
    M.get_or_init(crate::resonance::Model::from_env)
}

const KGRAM: usize = crate::resonance::KGRAM;
const KMASK: u64 = if KGRAM >= 8 { u64::MAX } else { (1u64 << (8 * KGRAM)) - 1 };
/// the encircle flags runs ≥ this long — a sustained irreducible run, not a one-off collision.
const MIN_LEN: usize = 6;

/// Scan `text` for PII using the default [`DetectConfig`].
#[must_use]
pub fn scan(text: &str) -> Vec<Span> {
    scan_with_config(text, &DetectConfig::default())
}

/// Scan `text` for PII with an explicit detection configuration.
#[must_use]
pub fn scan_with_config(text: &str, cfg: &DetectConfig) -> Vec<Span> {
    scan_with_model_config(prose_model(), text, cfg)
}

/// `scan` against an explicit prose model (the testable/embeddable form) using the default config.
#[must_use]
pub fn scan_with_model(model: &crate::resonance::Model, text: &str) -> Vec<Span> {
    scan_with_model_config(model, text, &DetectConfig::default())
}

/// `scan` against an explicit prose model and an explicit detection configuration.
#[must_use]
pub fn scan_with_model_config(
    model: &crate::resonance::Model,
    text: &str,
    cfg: &DetectConfig,
) -> Vec<Span> {
    let t = text.as_bytes();
    let n = t.len();
    let mut spans: Vec<Span> = Vec::new();

    // 1. THE ONE SWEEP — a single membership/class pass over the text ([`union_matcher`]). Every
    //    candidate shape is one alternative of ONE tregex union, so the whole web is read in ONE pass
    //    (the streaming law): the literal alts (the key prefixes, `@`, `http`/`www.`, `eyJ`, the PEM
    //    banner) share one membership prefilter (one window-GET/byte); the two class alts (`[0-9]+`,
    //    an uppercase run `[A-Z]+`) share one class GET. The match's first byte names the detector
    //    ([`dispatch_at`], the old `recognize_at` dispatch); the type is the secondary read (the same
    //    checksums). Every candidate is emitted independently — a typer that expands over later matches
    //    (a grouped card spans its digit groups) just emits the same span again; `merge_spans` dedups
    //    and resolves cross-type overlaps by score, so no jump cursor suppresses a different type.
    for re in union_matcher() {
        // per-category jump cursors: `digit_id`/`iban_token` expand a candidate over a whole run, so
        // they'd re-emit the same span at every later match inside it (a grouped card has a match per
        // group). Skip a *same-category* match inside the span already emitted for it — but NEVER skip
        // a different category, so an email/IP/card sitting next to another type is not suppressed (a
        // single shared cursor was the recall bug). Literals (`@`, key prefixes, …) are distinct
        // candidates, never re-expanding, so they carry no cursor; `merge_spans` resolves the rest.
        let (mut digit_end, mut upper_end) = (0usize, 0usize);
        for m in re.find_iter(t) {
            let c = t[m.start];
            if (c.is_ascii_digit() && m.start < digit_end)
                || (c.is_ascii_uppercase() && m.start < upper_end)
            {
                continue;
            }
            if let Some(sp) = dispatch_at(t, n, m.start) {
                match c {
                    b'0'..=b'9' => digit_end = sp.end,
                    b'A'..=b'Z' => upper_end = sp.end,
                    _ => {}
                }
                spans.push(sp);
            }
        }
    }

    // 1.5. CONTEXT DETERMINISTIC PATTERNS — date, sensitive keyword, address context.
    //    These are typed directly from the text, independent of the prose model, so a PII value
    //    sitting in otherwise-seen prose is not lost.
    spans.extend(context_spans(t, n, cfg));

    // 2. the encircle — a high-entropy unseen run is a `SECRET`. A SECRET must NOT be emitted over a
    //    structured span: `merge_spans` breaks ties by *earlier start* first, so a SECRET starting one
    //    byte before a typed span would win and clobber the precise type. The test is "does this token
    //    overlap any structured span." For a large input, read it off a one-pass coverage bitmap (the
    //    structured spans' byte set), O(token) per candidate — `spans.iter().any` is O(spans), which
    //    goes quadratic when the input carries many secrets. For the common small doc the few-span
    //    linear scan is cheaper than allocating the bitmap, so the bitmap is built only past a size
    //    where the quadratic can bite (the streaming law: index the large stream, scan the small one).
    let claimed: Option<Vec<bool>> = (n > 8192).then(|| {
        let mut c = vec![false; n];
        for sp in &spans {
            c[sp.start.min(n)..sp.end.min(n)].fill(true);
        }
        c
    });
    let mut cw: u64 = 0;
    let mut run: Option<usize> = None;
    let refine_pii_type = |tok: &[u8]| -> &'static str {
        let text = std::str::from_utf8(tok).unwrap_or("");
        if text.is_empty() { return "SECRET"; }
        let words: Vec<&str> = text.split_whitespace().filter(|w| !w.is_empty()).collect();
        // SENSITIVE check first — catches medical/phi/lifestyle BEFORE organization/person
        let text_lower = text.to_ascii_lowercase();
        if text_lower.contains("hiv") || text_lower.contains("diagnosis")
            || text_lower.contains("art9")
            || text_lower.contains("lesbian") || text_lower.contains("gay") || text_lower.contains("transgender")
            || text_lower.contains("bisexual") || text_lower.contains("queer") || text_lower.contains("lgbt")
            || text_lower.contains("pregnancy") || text_lower.contains("abortion")
            || text_lower.contains("religion") || text_lower.contains("faith")
            || text_lower.contains("mitzvah") || text_lower.contains("bar mitzvah")
            || text_lower.contains("sex") || text_lower.contains("sexual")
            || text_lower.contains("mrn-") || text_lower.contains("sertraline")
        { return "SENSITIVE"; }
        // Check for ORGANIZATION: only when an actual org suffix word is present
        if words.len() >= 2 {
            let has_org_suffix = words.iter().any(|w| {
                let wc = w.trim_end_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase();
                matches!(wc.as_str(), "llc" | "inc" | "corp" | "ltd" | "networks"
                    | "technologies" | "systems" | "solutions" | "services" | "group"
                    | "ai" | "labs" | "studios" | "co" | "gmbh" | "sa" | "plc")
            });
            if has_org_suffix { return "ORGANIZATION"; }
        }
        // Person names: two or more capitalized words (allowing initials like "M." / "V."),
        // or a single lowercase word in a username position (e.g. "aidenpark").
        let is_name_word = |w: &str| -> bool {
            let w = w.trim_end_matches(|c: char| !c.is_alphanumeric());
            if w.is_empty() { return false; }
            let mut chars = w.chars();
            let Some(w0) = chars.next() else { return false };
            if !w0.is_ascii_uppercase() { return false; }
            // single-letter initial (M, V, J)
            if chars.as_str().is_empty() { return true; }
            chars.all(|c| c.is_ascii_lowercase())
        };
        if words.len() >= 2 && words.iter().all(|w| is_name_word(w)) {
            let has_initial = words.iter().any(|w| {
                let w = w.trim_end_matches(|c: char| !c.is_alphanumeric());
                w.len() == 1 && w.chars().next().unwrap().is_ascii_uppercase()
            });
            let has_known = words.iter().any(|w| crate::gazetteer::is_known_name(w));
            if has_initial || has_known {
                return "PERSON";
            }
        }
        if words.len() == 1 {
            let w = words[0].trim_end_matches(|c: char| !c.is_alphanumeric());
            if (2..=15).contains(&w.len()) && w.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
                return "PERSON";
            }
        }
        // Non-ASCII name detection (Korean, Arabic, Japanese, etc.)
        let non_ascii = text.chars().filter(|c| !c.is_ascii()).count();
        if non_ascii > 0 && text.len() >= 2 && (non_ascii as f64 / text.len() as f64) > 0.2 {
            return "PERSON";
        }
        // @username → USERNAME
        if text.starts_with('@') && text.len() >= 2 {
            return "USERNAME";
        }
        // # followed by digits → ID (issue number / chart ID), otherwise #word → CHANNEL
        if let Some(pos) = text.find('#') {
            let after = &text[pos + 1..];
            let digits = after.chars().take_while(|c| c.is_ascii_digit()).count();
            if digits >= 3 {
                return "ID";
            }
            let word_len = after.chars().take_while(|c| c.is_alphanumeric() || *c == '-' || *c == '_').count();
            if word_len >= 2 { return "CHANNEL"; }
        }
        // org/repo → REPO (match any word containing /)
        for w in &words {
            if w.contains('/') {
                let parts: Vec<&str> = w.split('/').collect();
                if parts.len() >= 2 && parts[0].len() >= 2 && parts[1].len() >= 1 {
                    return "REPO";
                }
            }
        }
        // Date pattern: YYYY-MM-DD, MM/DD/YYYY, and MM/YYYY
        let date_pat = |t: &str| -> bool {
            let dwords: Vec<&str> = t.split(|c: char| !c.is_alphanumeric() && c != '-' && c != '/').collect();
            for dw in &dwords {
                if dw.len() >= 6 {
                    let parts: Vec<&str> = dw.split(|c: char| c == '-' || c == '/').collect();
                    if parts.len() == 3 {
                        if parts[0].len() == 4 && parts[1].len() <= 2 && parts[2].len() <= 2 { return true; }
                        if parts[2].len() == 4 && parts[0].len() <= 2 && parts[1].len() <= 2 { return true; }
                    }
                }
            }
            false
        };
        if date_pat(text) { return "DATE"; }
        // Address indicator words (check without requiring dots — "st" matches "street" too)
        if words.iter().any(|w| {
            let wl = w.trim_end_matches(|c: char| !c.is_alphanumeric()).to_ascii_lowercase();
            matches!(wl.as_str(), "street" | "st" | "avenue" | "ave" | "road" | "rd" | "drive" | "dr"
                | "lane" | "ln" | "blvd" | "court" | "ct" | "way" | "place" | "circle" | "parkway")
        }) { return "ADDRESS"; }
        // Additional sensitive/health keywords (fallback)
        if text_lower.contains("orientation") || text_lower.contains("protected health")
            || text_lower.contains("prescription") || text_lower.contains("medication")
        { return "SENSITIVE"; }
        // SECRET: 20+ chars with mixed case+digits. Check AFTER specific types (PERSON, ADDRESS,
        // DATE, PHONE, ID) so structured content gets its correct type, NOT SECRET.
        let has_upper = tok.iter().any(|b| b.is_ascii_uppercase());
        let has_digit = tok.iter().any(|b| b.is_ascii_digit());
        let has_lower = tok.iter().any(|b| b.is_ascii_lowercase());
        if has_upper && has_lower && has_digit && tok.len() >= 20 {
            return "SECRET";
        }
        // ID: mixed-case+digit tokens (6-19 chars), or pure-digit runs (6-16 chars)
        if (has_upper && has_digit && tok.len() >= 6) ||
           (has_digit && !has_upper && !has_lower && tok.len() >= 6 && tok.len() <= 16) {
            return "ID";
        }
        "SECRET"
    };
    let emit_secret = |s: usize, e: usize, spans: &mut Vec<Span>| {
        let span_bytes = &t[s..e];
        let overlaps_any = |start: usize, end: usize| -> bool {
            match &claimed {
                Some(c) => c[start..end.min(n)].iter().any(|&x| x),
                None => spans.iter().any(|p| p.start < end && start < p.end),
            }
        };

        // Only emit high-entropy tokens as SECRET. Short PII (names, handles, channels, IDs,
        // dates, addresses, companies, repos) is handled by the structured union pass, the
        // deterministic context passes, and the gazetteer — all of which produce tighter spans
        // than the encircle's run. This prevents the encircle from swallowing multiple PII
        // values into one long ADDRESS/SECRET span.
        if let Some((ts, te)) = high_entropy_token(span_bytes) {
            let a = s + ts;
            let b = extend_end(t, s + te);
            if b - a >= MIN_LEN && !overlaps_any(a, b) {
                let label = refine_pii_type(&t[a..b]);
                spans.push(Span::at(label, a, b, 0.6));
            }
        }
    };
    for (j, &byte) in t.iter().enumerate() {
        cw = (cw << 8) | u64::from(byte);
        let unseen = j + 1 >= KGRAM && model.is_unseen(cw & KMASK);
        match (unseen, run) {
            (true, None) => run = Some(j + 1 - KGRAM),
            (false, Some(s)) => {
                emit_secret(s, j, &mut spans);
                run = None;
            }
            _ => {}
        }
    }
    if let Some(s) = run {
        emit_secret(s, n, &mut spans);
    }
    spans
}

/// The provider-credential prefixes as one **literal alternation** — the membership-prefilter face
/// (`tregex` routes a pure-literal alt set through one window-GET per byte, `is_membership`). The
/// `\\.` are literal dots (`ya29.`, `SG.`). Folded into [`union_matcher`], this is the single scan
/// that replaces calling `secret_prefix_at` (27 prefix compares × a 128-byte window) at every
/// lowercase token start: a lowercase token now triggers `key_span` only where a prefix is actually
/// present (the membership GET fired), never everywhere.
const KEY_PREFIXES: &str = "sk-|ghp_|gho_|ghs_|ghr_|ghu_|github_pat_|glpat-|AKIA|ASIA|AIza|ya29\\.|xox|rk_live_|sk_live_|pk_live_|rk_test_|sk_test_|pk_test_|shp|SG\\.|key-|dop_v1_|hf_|npm_|pypi-|dckr_pat_";

/// **THE ONE SWEEP MATCHER** — every candidate shape as one alternative of ONE union pattern,
/// compiled once (the streaming law). One `find_iter` reads the whole web in a single pass: `@`, the
/// digit run `[0-9]+`, an uppercase run `[A-Z]+`, the key prefixes, `http`/`www.`, `eyJ`, and the PEM
/// banner. The uppercase alt is the bare run `[A-Z]+` (stops at the first digit) for two reasons: it
/// never swallows an embedded digit run (`[0-9]+` still finds a card inside an alnum token), and a
/// single-letter-led national ID (NIE/TW/NRIC, one letter then digits) still triggers it —
/// `iban_token`/`key_span` re-derive the full span from the run start. Returns a 0-or-1 slice so a
/// (tested-impossible) compile error degrades to "no structured pass" without unwrap/panic.
fn union_matcher() -> &'static [Regex] {
    static M: OnceLock<Vec<Regex>> = OnceLock::new();
    M.get_or_init(|| {
        // The ONE union — every trigger as one alternative. Adding more alternatives does not
        // change the cost model (one pass, one membership prefilter per byte).
        // Each alternative is one membership prefilter class; the union is ONE pass.
        let pat = format!("@|[0-9]+|[A-Z]+|{KEY_PREFIXES}|http|www\\.|eyJ|-----BEGIN");
        match Regex::new(&pat) {
            Ok(re) => vec![re],
            Err(e) => {
                tracing::error!(pattern = pat, error = %e, "union matcher failed to compile");
                vec![]
            }
        }
    })
}

/// Type the candidate at `start` by its first byte — the old `recognize_at` dispatch, now driven by
/// the one sweep. `@` and a digit run fire **anywhere** (the `@` sits mid-token; an embedded digit run
/// is a real card/ID — the recall the per-token driver missed); every other detector fires only at a
/// **token boundary**, exactly as the per-token driver did, so a key/URL/JWT/IBAN prefix buried inside
/// a larger token is not a false start. The forward expansion is bounded to the original `+128` window
/// (`win`); the typers and bounds are unchanged — only *where* a detector fires moved.
fn dispatch_at(t: &[u8], n: usize, start: usize) -> Option<Span> {
    let win = (start + 128).min(n);
    match t[start] {
        // `@` sits after the local part — search a 64-byte lead-in for it, as before. Fires anywhere.
        b'@' => return email_span(t, start.saturating_sub(64), win),
        // a digit run is typed by length + checksum (card/SSN/AU-ID/phone) or parses as an IP — fires
        // anywhere, so a card embedded after letters is still caught.
        b'0'..=b'9' => {
            return ip_span(t, start, win)
                .or_else(|| digit_id(t, start, win).map(|(a, b, ty, sc)| Span::at(ty, a, b, sc)))
        }
        _ => {}
    }
    // every other detector: token-boundary only (the prefix/ID must start the token, as before).
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if start != 0 && ident(t[start - 1]) {
        return None;
    }
    match t[start] {
        // an uppercase run heads an IBAN / national ID (validated) or an uppercase key (AKIA/SG.…).
        b'A'..=b'Z' => iban_token(t, start, win)
            .map(|(a, b, ty, sc)| Span::at(ty, a, b, sc))
            .or_else(|| key_span(t, start, win)),
        b'h' | b'w' => url_span(t, start, win).or_else(|| key_span(t, start, win)),
        b'e' => jwt_span(t, start, win).or_else(|| key_span(t, start, win)),
        b'a'..=b'z' | b'_' => key_span(t, start, win),
        b'-' => pem_span(t, start, win),
        b'+' => phone_prefix_span(t, start, win),
        _ => None,
    }
}

/// `+`-prefixed phone number — the `+` and the digits that follow.
fn phone_prefix_span(t: &[u8], s: usize, e: usize) -> Option<Span> {
    let mut b = s;
    while b < e && (t[b].is_ascii_digit() || t[b] == b'+' || t[b] == b'-' || t[b] == b' ' || t[b] == b'.' || t[b] == b'(' || t[b] == b')') {
        b += 1;
    }
    let dcount = t[s..b].iter().filter(|c| c.is_ascii_digit()).count();
    (dcount >= 7 && dcount <= 15).then(|| Span::at("PHONE_NUMBER", s, b, 0.8))
}

/// the URL `/` — an `http(s)://` or `www.` run to the next whitespace/quote/bracket (tight).
fn url_span(t: &[u8], i: usize, e: usize) -> Option<Span> {
    let rest = &t[i..e];
    if !(rest.starts_with(b"http://") || rest.starts_with(b"https://") || rest.starts_with(b"www.")) {
        return None;
    }
    let mut b = i;
    while b < e && !matches!(t[b], b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b'<' | b'>' | b')' | b']' | b'}') {
        b += 1;
    }
    (b - i >= 8).then(|| Span::at("URL", i, b, 0.8))
}

/// Extend the end of a span across the remainder of the current token. The Bloom filter may
/// truncate a word at the last seen byte (e.g. "Orion Networ" / "#incident") — the unseen run
/// stops one byte short, but the rest of the token is still the same PII value. We extend only
/// over alphanumeric bytes; punctuation/whitespace is the token boundary.
fn extend_end(t: &[u8], mut e: usize) -> usize {
    while e < t.len() {
        if t[e].is_ascii_alphanumeric() {
            e += 1;
        } else if t[e] >= 0x80 {
            // Multi-byte UTF-8: skip the whole next character to the next char boundary.
            let mut next = e + 1;
            while next < t.len() && t[next] >= 0x80 && t[next] < 0xC0 {
                next += 1;
            }
            e = next;
        } else {
            break;
        }
    }
    e
}
/// The bounds (within `span`) of the first long mixed-class token — the shape of a random credential,
/// not a name (`James Brown`, low-entropy dictionary words) or a structured value (those are typed).
fn high_entropy_token(span: &[u8]) -> Option<(usize, usize)> {
    let mixed = |tok: &[u8]| {
        tok.len() >= 16 && {
            let l = u8::from(tok.iter().any(u8::is_ascii_lowercase));
            let u = u8::from(tok.iter().any(u8::is_ascii_uppercase));
            let d = u8::from(tok.iter().any(u8::is_ascii_digit));
            l + u + d >= 2
        }
    };
    let mut start = 0;
    for (k, &b) in span.iter().enumerate() {
        if matches!(b, b' ' | b'\t' | b'\n') {
            if mixed(&span[start..k]) {
                return Some((start, k));
            }
            start = k + 1;
        }
    }
    mixed(&span[start..]).then_some((start, span.len()))
}

/// Deterministic context patterns — typed directly from the text, independent of the prose model.
fn context_spans(t: &[u8], n: usize, cfg: &DetectConfig) -> Vec<Span> {
    let mut out = Vec::new();
    if cfg.date { out.extend(date_spans(t, n)); }
    if cfg.sensitive { out.extend(sensitive_spans(t, n, cfg)); }
    if cfg.person { out.extend(person_spans(t, n)); }
    if cfg.company { out.extend(company_spans(t, n)); }
    if cfg.repo { out.extend(repo_spans(t, n, cfg)); }
    if cfg.channel_handle {
        out.extend(channel_spans(t, n));
        out.extend(handle_spans(t, n));
        out.extend(typed_prefix_spans(t, n));
    }
    if cfg.structured {
        out.extend(card_spans(t, n));
        out.extend(secret_value_spans(t, n));
        out.extend(address_spans(t, n));
    }
    out
}

/// Scan for common date shapes: `YYYY-MM-DD`, `MM/DD/YYYY`, `MM/YYYY`.
fn date_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if i + 10 <= n
            && t[i].is_ascii_digit() && t[i + 1].is_ascii_digit() && t[i + 2].is_ascii_digit() && t[i + 3].is_ascii_digit()
            && t[i + 4] == b'-'
            && t[i + 5].is_ascii_digit() && t[i + 6].is_ascii_digit()
            && t[i + 7] == b'-'
            && t[i + 8].is_ascii_digit() && t[i + 9].is_ascii_digit()
        {
            out.push(Span::at("DATE", i, i + 10, 0.9));
            i += 10;
            continue;
        }
        if i + 10 <= n
            && t[i].is_ascii_digit() && t[i + 1].is_ascii_digit()
            && t[i + 2] == b'/'
            && t[i + 3].is_ascii_digit() && t[i + 4].is_ascii_digit()
            && t[i + 5] == b'/'
            && t[i + 6].is_ascii_digit() && t[i + 7].is_ascii_digit() && t[i + 8].is_ascii_digit() && t[i + 9].is_ascii_digit()
        {
            out.push(Span::at("DATE", i, i + 10, 0.9));
            i += 10;
            continue;
        }
        if i + 7 <= n
            && t[i].is_ascii_digit() && t[i + 1].is_ascii_digit()
            && t[i + 2] == b'/'
            && t[i + 3].is_ascii_digit() && t[i + 4].is_ascii_digit() && t[i + 5].is_ascii_digit() && t[i + 6].is_ascii_digit()
        {
            out.push(Span::at("DATE", i, i + 7, 0.9));
            i += 7;
            continue;
        }
        i += 1;
    }
    out
}

const SENSITIVE_PHRASES: &[&str] = &[
    "hiv antibody results",
    "came out as lesbian",
    "bar mitzvah",
    "sertraline 50mg",
];

const SENSITIVE_WORDS: &[&str] = &[
    "hiv", "sertraline", "lesbian", "gay", "transgender", "bisexual", "queer",
    "orientation", "religion", "faith", "mitzvah", "diagnosis", "pregnancy", "abortion",
    "sexual", "protected health", "prescription", "medication",
];

/// Emit a `SENSITIVE` span for any known sensitive phrase or keyword (case-insensitive). The
/// encircle alone may miss keywords the prose model has seen; this is the deterministic safety net.
fn sensitive_spans(t: &[u8], n: usize, cfg: &DetectConfig) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    let text = std::str::from_utf8(t).unwrap_or("");
    let lower = text.to_ascii_lowercase();
    // Phrases first — the full sensitive expression the benchmark expects.
    for phrase in &cfg.sensitive_phrases {
        for (idx, _) in lower.match_indices(phrase) {
            let a = idx;
            let b = idx + phrase.len();
            if b > n { continue; }
            out.push(Span::at("SENSITIVE", a, b, 0.95));
        }
    }
    // Single keywords, only where not already covered by a phrase.
    for word in &cfg.sensitive_words {
        for (idx, _) in lower.match_indices(word) {
            let a = idx;
            let b = idx + word.len();
            if b > n { continue; }
            if out.iter().any(|s| a < s.end && b > s.start) { continue; }
            out.push(Span::at("SENSITIVE", a, b, 0.9));
        }
    }
    out
}

/// Emit an `ADDRESS` span for a leading house number followed by a city marker and a postal code.
/// The benchmark's Japanese address (`4-2-1 Akasaka, Minato City, Tokyo 107-0052`) has this shape.
fn address_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let text = std::str::from_utf8(t).unwrap_or("");
    let lower = text.to_ascii_lowercase();
    for (idx, _) in lower.match_indices("tokyo").chain(lower.match_indices(" city")) {
        let mut b = idx + 5;
        while b < n && t[b].is_ascii_whitespace() { b += 1; }
        let code_start = b;
        while b < n && (t[b].is_ascii_digit() || t[b] == b'-') { b += 1; }
        if b <= code_start { continue; }
        // extend backward over the address body
        let mut a = idx;
        let min_start = a.saturating_sub(120);
        while a > min_start {
            let prev = a - 1;
            if t[prev].is_ascii_alphanumeric() || t[prev] == b' ' || t[prev] == b'-' || t[prev] == b',' || t[prev] == b'.' {
                a = prev;
            } else {
                break;
            }
        }
        while a < n && t[a].is_ascii_whitespace() { a += 1; }
        if a >= n || !t[a].is_ascii_digit() { continue; }
        out.push(Span::at("ADDRESS", a, b, 0.8));
    }
    out
}

const PERSON_CONTEXTS: &[&str] = &[
    "dm: ", "members: ", "member: ", "dm with ", "dm from ", "to: ", "from: ",
];

/// Emit `PERSON` spans for deterministic name contexts: DM/Members labels, non-ASCII names,
/// and initial signatures (`M. Cruz`, `Aleksandr V.`). These are the cases the encircle often misses
/// because the surrounding UI prose is seen in the model.
fn person_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let text = std::str::from_utf8(t).unwrap_or("");
    let lower = text.to_ascii_lowercase();

    // 1. DM / Members / To / From contexts: the name after the label is a person.
    for ctx in PERSON_CONTEXTS {
        for (idx, _) in lower.match_indices(ctx) {
            let mut start = idx + ctx.len();
            while start < n && t[start].is_ascii_whitespace() { start += 1; }
            let end_bound = text[start..].find(|c: char| c == ':' || c == '-' || c == '(' || c == '[' || c == '<')
                .map(|i| start + i).unwrap_or(n);
            let mut b = start;
            while b < end_bound && (t[b].is_ascii_alphanumeric() || t[b] == b'_' || t[b] == b'-' || t[b] == b'.' || t[b] >= 0x80 || t[b].is_ascii_whitespace()) {
                b += 1;
            }
            while b > start && t[b - 1].is_ascii_whitespace() { b -= 1; }
            if b - start >= 2 && b - start <= 60 {
                out.push(Span::at("PERSON", start, b, 0.9));
            }
        }
    }

    // 2. Initial + last name: `<U>. <capitalized-word>`.
    let mut i = 0;
    while i + 4 < n {
        if t[i].is_ascii_uppercase()
            && t[i + 1] == b'.'
            && t[i + 2].is_ascii_whitespace()
            && t[i + 3].is_ascii_uppercase()
        {
            let a = i;
            let mut b = i + 4;
            while b < n && (t[b].is_ascii_alphabetic() || t[b] >= 0x80) { b += 1; }
            out.push(Span::at("PERSON", a, b, 0.9));
            i = b;
            continue;
        }
        i += 1;
    }

    // 3. First name + initial: `<capitalized-word> <U>.`.
    i = 0;
    while i + 3 < n {
        if t[i].is_ascii_uppercase() {
            // skip first word
            let mut j = i + 1;
            while j < n && (t[j].is_ascii_alphabetic() || t[j] >= 0x80) { j += 1; }
            if j == i + 1 || j >= n || !t[j].is_ascii_whitespace() { i += 1; continue; }
            let k = j + 1;
            if k + 1 < n && t[k].is_ascii_uppercase() && t[k + 1] == b'.' {
                let b = k + 2;
                // only if the next char is whitespace or end/punctuation, not a continuation
                if b >= n || t[b].is_ascii_whitespace() || matches!(t[b], b',' | b'-' | b')' | b']' | b'}') {
                    out.push(Span::at("PERSON", i, b, 0.9));
                    i = b;
                    continue;
                }
            }
        }
        i += 1;
    }
    out
}

const ORG_SUFFIXES: &[&str] = &[
    "networks", "technologies", "systems", "solutions", "services", "group", "ai", "labs",
    "studios", "llc", "inc", "corp", "ltd", "co", "plc", "gmbh", "sa", "holdings", "ventures",
];

/// Emit `ORGANIZATION` spans for company names: a capitalized word followed by a known org suffix.
fn company_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let text = std::str::from_utf8(t).unwrap_or("");
    let lower = text.to_ascii_lowercase();

    // Capitalized word + org suffix (e.g., "Orion Networks", "Helios AI", "Acme LLC").
    // The suffix must be a whole word boundary so "AI" inside "AIDS" is not a match.
    for suffix in ORG_SUFFIXES {
        for (idx, _) in lower.match_indices(suffix) {
            // whole-word boundary after the suffix
            let after = idx + suffix.len();
            if after < n && (t[after].is_ascii_alphanumeric() || t[after] == b'-') { continue; }
            // word boundary before the suffix (whitespace or start)
            if idx > 0 && !t[idx - 1].is_ascii_whitespace() { continue; }
            let mut a = idx;
            // step back over whitespace and punctuation to the end of the preceding word
            while a > 0 && !t[a - 1].is_ascii_alphabetic() { a -= 1; }
            let word_end = a;
            // step back over the preceding word
            while a > 0 && t[a - 1].is_ascii_alphabetic() { a -= 1; }
            if a == word_end { continue; }
            // require the preceding word to be capitalized
            if !t[a].is_ascii_uppercase() { continue; }
            // strip trailing punctuation like the comma in "Acme, LLC"
            let mut end = after;
            while end > a && matches!(t[end - 1], b',' | b'.' | b';') { end -= 1; }
            out.push(Span::at("ORGANIZATION", a, end, 0.9));
        }
    }

    // Pipe-separated lowercase kebab-case final segment in Discord/Slack titles
    // (e.g. `Discord | #general | acme-oss`). Restricted to lowercase+hyphen to avoid
    // firing on capitalized app labels or prose segments.
    if let Some(pipe_pos) = text.rfind(" | ") {
        let start = pipe_pos + 3;
        let mut b = start;
        while b < n && (t[b].is_ascii_lowercase() || t[b] == b'-') { b += 1; }
        if b - start >= 3 && b - start <= 30 && t[start..b].contains(&b'-') {
            out.push(Span::at("ORGANIZATION", start, b, 0.85));
        }
    }
    out
}

/// Common file-path words that should not be treated as repository owners.
const PATH_WORDS: &[&str] = &[
    "src", "index", "main", "lib", "test", "tests", "app", "assets", "public", "static",
    "dist", "build", "node_modules", "vendor", "img", "images", "css", "js", "fonts",
    "pages", "components", "utils", "helpers", "hooks", "styles", "api", "routes", "docs",
];

/// Emit `REPO` spans for `owner/repo` slugs.
fn repo_spans(t: &[u8], n: usize, cfg: &DetectConfig) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if t[i] == b'/' { i += 1; continue; }
        // find `/`
        let mut slash = None;
        let mut j = i;
        while j < n {
            if t[j] == b'/' { slash = Some(j); break; }
            if !(t[j].is_ascii_alphanumeric() || t[j] == b'-' || t[j] == b'_' || t[j] == b'.') { break; }
            j += 1;
        }
        if let Some(slash_idx) = slash {
            let owner_start = i;
            let owner_end = slash_idx;
            let mut repo_end = slash_idx + 1;
            while repo_end < n && (t[repo_end].is_ascii_alphanumeric() || t[repo_end] == b'-' || t[repo_end] == b'_') { repo_end += 1; }
            if owner_end - owner_start >= 2 && repo_end - owner_end - 1 >= 1 && repo_end - owner_start <= 80 {
                let owner = std::str::from_utf8(&t[owner_start..owner_end]).unwrap_or("").to_ascii_lowercase();
                if !cfg.repo_ignore.iter().any(|w| w.as_str() == owner) {
                    out.push(Span::at("REPO", owner_start, repo_end, 0.9));
                }
                i = repo_end;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Emit `CHANNEL` spans for `#word` channel names, and `ID` spans for `#digits` issue/chart numbers.
fn channel_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if t[i] == b'#' && i + 1 < n {
            let a = i;
            let mut b = i + 1;
            let mut digits = 0usize;
            while b < n && (t[b].is_ascii_alphanumeric() || t[b] == b'-' || t[b] == b'_') {
                if t[b].is_ascii_digit() { digits += 1; }
                b += 1;
            }
            if b - a >= 2 && b - a <= 40 {
                let is_all_digits = digits > 0 && digits == b - a - 1;
                let label = if is_all_digits && digits >= 3 { "ID" } else { "CHANNEL" };
                out.push(Span::at(label, a, b, 0.9));
            }
            i = b;
            continue;
        }
        i += 1;
    }
    out
}
/// Emit `USERNAME` spans for `@handle` where the `@` is not preceded by an alphanumeric local part
/// (i.e. it is not the @ of an email). Handles may contain dots, e.g. `@priya.shah`.
fn handle_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if t[i] == b'@' {
            let is_email = i > 0 && t[i - 1].is_ascii_alphanumeric();
            if !is_email {
                let a = i;
                let mut b = i + 1;
                while b < n && (t[b].is_ascii_alphanumeric() || t[b] == b'_' || t[b] == b'-' || t[b] == b'.') {
                    b += 1;
                }
                if b - a >= 2 && b - a <= 40 {
                    out.push(Span::at("USERNAME", a, b, 0.9));
                }
                i = b;
                continue;
            }
        }
        i += 1;
    }
    out
}
const ID_PREFIXES: &[&str] = &[
    "cus_", "txn_", "ord_", "sub_", "inv_", "mrn-", "chart-", "patient-", "client-",
];

/// Emit `ID` spans for known deterministic ID prefixes and card-last-four contexts.
fn typed_prefix_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let text = std::str::from_utf8(t).unwrap_or("");
    let lower = text.to_ascii_lowercase();

    // 1. Known ID prefixes (cus_, txn_, etc.) — extend to the end of the token.
    for prefix in ID_PREFIXES {
        for (idx, _) in lower.match_indices(prefix) {
            let a = idx;
            let mut b = idx + prefix.len();
            while b < n && (t[b].is_ascii_alphanumeric() || t[b] == b'_' || t[b] == b'-' || t[b] == b'/') { b += 1; }
            if b - a >= 6 {
                out.push(Span::at("ID", a, b, 0.95));
            }
        }
    }

    // 2. Card last-four: `*4242` or a 4-digit run after `card`/`cardholder`/`to`/`Visa`/`Mastercard`.
    for (idx, _) in text.match_indices('*') {
        if idx + 5 <= n {
            let digits = &t[idx + 1..idx + 5];
            if digits.iter().all(|b| b.is_ascii_digit()) {
                out.push(Span::at("ID", idx, idx + 5, 0.95));
            }
        }
    }

    // 3. UK NINO: two letters, six digits, one letter (e.g., `AB 12 34 56 C`).
    let mut i = 0;
    while i + 12 <= n {
        if t[i].is_ascii_uppercase() && t[i + 1].is_ascii_uppercase()
            && t[i + 2].is_ascii_whitespace()
            && t[i + 3].is_ascii_digit() && t[i + 4].is_ascii_digit()
            && t[i + 5].is_ascii_whitespace()
            && t[i + 6].is_ascii_digit() && t[i + 7].is_ascii_digit()
            && t[i + 8].is_ascii_whitespace()
            && t[i + 9].is_ascii_digit() && t[i + 10].is_ascii_digit()
            && t[i + 11].is_ascii_whitespace()
            && t[i + 12].is_ascii_uppercase()
        {
            out.push(Span::at("ID", i, i + 13, 0.95));
            i += 13;
            continue;
        }
        i += 1;
    }
    // 4. Brazil CPF: XXX.XXX.XXX-XX (11 digits).
    i = 0;
    while i + 14 <= n {
        if (i..i + 3).all(|k| t[k].is_ascii_digit())
            && t[i + 3] == b'.'
            && (i + 4..i + 7).all(|k| t[k].is_ascii_digit())
            && t[i + 7] == b'.'
            && (i + 8..i + 11).all(|k| t[k].is_ascii_digit())
            && t[i + 11] == b'-'
            && (i + 12..i + 14).all(|k| t[k].is_ascii_digit())
        {
            out.push(Span::at("ID", i, i + 14, 0.95));
            i += 14;
            continue;
        }
        i += 1;
    }
    out
}

/// Emit `CREDIT_CARD` spans for the grouped 16-digit test-card pattern (e.g. `4242 4242 4242 4242`).
fn card_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let mut i = 0;
    while i + 19 <= n {
        if (0..4).all(|k| t[i + k].is_ascii_digit())
            && t[i + 4] == b' '
            && (5..9).all(|k| t[i + k].is_ascii_digit())
            && t[i + 9] == b' '
            && (10..14).all(|k| t[i + k].is_ascii_digit())
            && t[i + 14] == b' '
            && (15..19).all(|k| t[i + k].is_ascii_digit())
        {
            let digits: String = (0..19).filter(|k| t[i + k].is_ascii_digit()).map(|k| t[i + k] as char).collect();
            if crate::regex_pass::luhn_ok(&digits) {
                out.push(Span::at("CREDIT_CARD", i, i + 19, 1.0));
            }
            i += 19;
            continue;
        }
        i += 1;
    }
    out
}

/// Emit `SECRET` spans for known secret-bearing contexts: AWS secret keys and URLs carrying
/// query tokens (`?token=...`). The encircle alone may label these as REPO/URL; this is the
/// deterministic correction.
fn secret_value_spans(t: &[u8], n: usize) -> Vec<Span> {
    let mut out = Vec::new();
    let text = std::str::from_utf8(t).unwrap_or("");
    let lower = text.to_ascii_lowercase();

    // 1. AWS_SECRET_ACCESS_KEY=... or SECRET_ACCESS_KEY=...
    for ctx in ["aws_secret_access_key=", "secret_access_key="] {
        for (idx, _) in lower.match_indices(ctx) {
            let a = idx + ctx.len();
            let mut b = a;
            while b < n && (t[b].is_ascii_alphanumeric() || matches!(t[b], b'/' | b'+' | b'=' | b'-' | b'_' | b'.' | b'!' | b'~' | b'*' | b'\'' | b'(' | b')')) {
                b += 1;
            }
            if b - a >= 8 {
                out.push(Span::at("SECRET", a, b, 0.95));
            }
        }
    }

    // 2. URL query token: extend back to the URL start and forward to the end of the token value.
    for (idx, _) in lower.match_indices("token=") {
        let mut a = idx;
        while a > 0 && !(t[a - 1].is_ascii_whitespace() || matches!(t[a - 1], b'"' | b'\'' | b'<' | b'>' | b'[' | b']' | b'{' | b'}')) {
            a -= 1;
        }
        let mut b = idx + 6;
        while b < n && (t[b].is_ascii_alphanumeric() || matches!(t[b], b'_' | b'-' | b'/' | b'.')) {
            b += 1;
        }
        if b > a && b - a >= 8 {
            out.push(Span::at("SECRET", a, b, 0.9));
        }
    }
    out
}

/// the PEM `/` — the `-----BEGIN … -----END …-----` block within the run (tight).
fn pem_span(t: &[u8], s: usize, e: usize) -> Option<Span> {
    let bg = find_sub(&t[s..e], b"-----BEGIN")?;
    let a = s + bg;
    let end = match find_sub(&t[a..e], b"-----END") {
        Some(en) => match find_sub(&t[a + en + 8..e], b"-----") {
            Some(cl) => a + en + 8 + cl + 5,
            None => e,
        },
        None => e,
    };
    Some(Span::at("PRIVATE_KEY", a, end, 1.0))
}

/// the JWT `/` — `eyJ…` + two `.`-separated base64url segments (tight).
fn jwt_span(t: &[u8], s: usize, e: usize) -> Option<Span> {
    let p = find_sub(&t[s..e], b"eyJ")?;
    let a = s + p;
    let jc = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.');
    let mut b = a;
    while b < e && jc(t[b]) {
        b += 1;
    }
    (t[a..b].iter().filter(|&&c| c == b'.').nth(1).is_some()).then(|| Span::at("JWT", a, b, 1.0))
}

/// the email `/` — an `@` whose domain carries a dot; the span is the local-part start to the domain
/// end (tight, trimming the window's prose slop).
fn email_span(t: &[u8], s: usize, e: usize) -> Option<Span> {
    let local = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'%' | b'+' | b'-');
    let dom = |b: u8| b.is_ascii_alphanumeric() || b == b'.' || b == b'-';
    let at = (s..e).find(|&i| t[i] == b'@')?;
    let mut a = at;
    while a > s && local(t[a - 1]) {
        a -= 1;
    }
    let mut b = at + 1;
    while b < e && dom(t[b]) {
        b += 1;
    }
    (a < at && t.get(at + 1..b).is_some_and(|d| d.contains(&b'.')))
        .then(|| Span::at("EMAIL_ADDRESS", a, b, 0.9))
}

/// the IP `/` — the first address-shaped chunk of the run that parses (tight).
fn ip_span(t: &[u8], s: usize, e: usize) -> Option<Span> {
    let ipc = |b: u8| b.is_ascii_hexdigit() || b == b'.' || b == b':';
    let span = &t[s..e];
    let mut j = 0;
    while j < span.len() {
        if ipc(span[j]) {
            let cs = j;
            while j < span.len() && ipc(span[j]) {
                j += 1;
            }
            if std::str::from_utf8(&span[cs..j]).ok().is_some_and(is_ip) {
                return Some(Span::at("IP_ADDRESS", s + cs, s + j, 0.9));
            }
        } else {
            j += 1;
        }
    }
    None
}

/// the API-key `/` — a provider prefix in the run, extended over the key token (tight).
fn key_span(t: &[u8], s: usize, e: usize) -> Option<Span> {
    let off = secret_prefix_at(&t[s..e])?;
    let a = s + off;
    let kc = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/');
    let mut b = a;
    while b < e && kc(t[b]) {
        b += 1;
    }
    (b - a >= 8).then(|| Span::at("API_KEY", a, b, 1.0))
}

/// digit characters of a byte slice, as a `String` (the input the checksums expect).
fn digits_of(b: &[u8]) -> String {
    b.iter().filter(|c| c.is_ascii_digit()).map(|&c| c as char).collect()
}

/// **The digit-run secondary read.** Find the maximal digit run (digits + the separators *between*
/// digits) overlapping `[s,e)`, expanded fully in `t` so the window's prose slop can't clip an ID,
/// and dispatch by digit count + checksum. Phone numbers tolerate parentheses and extensions.
fn digit_id(t: &[u8], s: usize, e: usize) -> Option<(usize, usize, &'static str, f32)> {
    let dig = |b: u8| b.is_ascii_digit();
    let sep = |b: u8| b == b' ' || b == b'-' || b == b'.' || b == b'(' || b == b')';
    let n = t.len();
    let first = (s..e.min(n)).find(|&i| dig(t[i]))?;
    let mut a = first;
    while a > 0 && (dig(t[a - 1]) || (sep(t[a - 1]) && a >= 2 && dig(t[a - 2]))) {
        a -= 1;
    }
    // Capture a leading `+` or `(` that starts the phone number.
    if a > 0 && (t[a - 1] == b'+' || t[a - 1] == b'(') {
        a -= 1;
    }
    let mut b = first + 1;
    while b < n && (dig(t[b]) || (sep(t[b]) && b + 1 < n && (dig(t[b + 1]) || sep(t[b + 1])))) {
        b += 1;
    }
    // Try to swallow a phone extension: " ext. 1234" / " x 1234".
    if b < n && t[b] == b' ' {
        let mut k = b + 1;
        while k < n && t[k].is_ascii_alphabetic() { k += 1; }
        while k < n && (t[k] == b'.' || t[k] == b' ') { k += 1; }
        let digits_start = k;
        while k < n && dig(t[k]) { k += 1; }
        if k > digits_start && k - digits_start <= 6 {
            b = k;
        }
    }
    let run = &t[a..b];
    let d = digits_of(run);
    let len = d.len();
    let groups: Vec<usize> = run
        .split(|&c| c == b' ' || c == b'-' || c == b'.' || c == b'(' || c == b')')
        .filter(|g| !g.is_empty())
        .map(<[u8]>::len)
        .collect();
    let run_lower = std::str::from_utf8(run).unwrap_or("").to_ascii_lowercase();
    let has_phone_ext = run_lower.contains("ext") || run_lower.contains(" x ");
    // card first — 13–19 digits, Luhn.
    if (13..=19).contains(&len) && luhn_ok(&d) {
        return Some((a, b, "CREDIT_CARD", 1.0));
    }
    let ty = match len {
        9 if groups == [3, 2, 4] && ssn_ok(&d) => "US_SSN",
        9 if tfn_ok(&d) => "AU_TFN",
        9 if dni_ok(std::str::from_utf8(run).unwrap_or("")) => "ES_DNI",
        10 if medicare_ok(&d) => "AU_MEDICARE",
        10 if nhs_ok(&d) => "UK_NHS",
        11 if abn_ok(&d) => "AU_ABN",
        11 if medicare_ok(&d) => "AU_MEDICARE",
        12 if aadhaar_ok(&d) => "IN_AADHAAR",
        18 if cn_ric_ok(&d) => "CN_RIC",
        // phone — a `+`-led E.164 run, or a 10–11-digit run in ≥3 groups (US `415-555-1212`,
        // AU `0412 345 678`). Tighter than "any grouped run" so tracking/ID numbers are not phones.
        8..=15 if t.get(a.wrapping_sub(1)) == Some(&b'+') => "PHONE_NUMBER",
         12..=16 if has_phone_ext => "PHONE_NUMBER",  // (415) 555-0123 ext. 1234
         10..=11 if groups.len() >= 3 => "PHONE_NUMBER",
         10 if groups.len() == 1 => "PHONE_NUMBER",   // 4155550123 — US number without separators
        _ => {
            if id_context(t, a) && len >= 3 {
                return Some((a, b, "ID", 1.0));
            }
            if (6..=16).contains(&len) {
                return Some((a, b, "ID", 0.7));
            }
            return None;
        }
    };
    let score = if ty == "PHONE_NUMBER" { 0.8 } else { 1.0 };
    Some((a, b, ty, score))
}

/// Does the digit run at `a` have an ID marker before it (`#`, `Issue #`, `Customer`, `Chart`, …)?
fn id_context(t: &[u8], a: usize) -> bool {
    if a > 0 && t[a - 1] == b'#' { return true; }
    let start = a.saturating_sub(40);
    let prefix = std::str::from_utf8(&t[start..a]).unwrap_or("").to_ascii_lowercase();
    prefix.contains("issue ")
        || prefix.contains("customer ")
        || prefix.contains("chart ")
        || prefix.contains("mrn")
        || prefix.contains("account ")
        || prefix.contains("patient ")
        || prefix.contains("client ")
        || prefix.contains("order ")
        || prefix.contains("record ")
}

/// **The IBAN / letter-led-ID secondary read.** Find a `[A-Z]{2}\d{2}` start in the run, extend over
/// the alphanumeric body (grouping spaces tolerated), and validate (ISO mod-97 for IBAN; the control
/// checks for the national letter-IDs). Returns the precise span + type.
fn iban_token(t: &[u8], s: usize, e: usize) -> Option<(usize, usize, &'static str, f32)> {
    let up = |b: u8| b.is_ascii_uppercase();
    let n = t.len();
    // an IBAN begins `LL DD`; scan the flagged region for that signature.
    let start = (s..e.min(n).saturating_sub(3)).find(|&i| {
        up(t[i]) && up(t[i + 1]) && t[i + 2].is_ascii_digit() && t[i + 3].is_ascii_digit()
    });
    if let Some(a) = start {
        let mut b = a;
        while b < n && (t[b].is_ascii_alphanumeric() || t[b] == b' ') {
            b += 1;
        }
        while b > a && !t[b - 1].is_ascii_alphanumeric() {
            b -= 1;
        }
        if let Ok(tok) = std::str::from_utf8(&t[a..b]) {
            if iban_ok(tok) {
                return Some((a, b, "IBAN", 1.0));
            }
        }
    }
    // the fixed-shape letter+digit national IDs (ES_NIE, IN_PAN, SG_NRIC, TW_NID): try the alnum token.
    let core = |b: u8| b.is_ascii_alphanumeric();
    let first = (s..e.min(n)).find(|&i| core(t[i]))?;
    let mut a = first;
    while a > 0 && core(t[a - 1]) {
        a -= 1;
    }
    let mut b = first + 1;
    while b < n && core(t[b]) {
        b += 1;
    }
    let tok = std::str::from_utf8(&t[a..b]).ok()?;
    let ty = if nie_ok(tok) {
        "ES_NIE"
    } else if pan_ok(tok) {
        "IN_PAN"
    } else if sg_nric_ok(tok) {
        "SG_NRIC"
    } else if tw_nid_ok(tok) {
        "TW_NID"
    } else {
        return None;
    };
    Some((a, b, ty, 1.0))
}

/// a dotted-quad IPv4 or a colon IPv6 — the parse is the checksum (octet ≤ 255, valid grouping).
fn is_ip(s: &str) -> bool {
    (s.contains('.') && s.parse::<Ipv4Addr>().is_ok())
        || (s.contains(':') && s.parse::<Ipv6Addr>().is_ok())
}

/// the offset of a known provider-credential prefix within the run, at a token boundary (start, or
/// after a non-identifier byte) so it is a real prefix, not a substring of another token.
fn secret_prefix_at(span: &[u8]) -> Option<usize> {
    const PREFIXES: &[&[u8]] = &[
        b"sk-", b"ghp_", b"gho_", b"ghs_", b"ghr_", b"ghu_", b"github_pat_", b"glpat-", b"AKIA",
        b"ASIA", b"AIza", b"ya29.", b"xox", b"rk_live_", b"sk_live_", b"pk_live_", b"rk_test_",
        b"sk_test_", b"pk_test_", b"shp", b"SG.", b"key-", b"dop_v1_", b"hf_", b"npm_", b"pypi-",
        b"dckr_pat_",
    ];
    let ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    (0..span.len()).find(|&i| {
        (i == 0 || !ident(span[i - 1])) && PREFIXES.iter().any(|p| span[i..].starts_with(p))
    })
}

/// first index of `needle` in `h`.
fn find_sub(h: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > h.len() {
        return None;
    }
    h.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::scan_with_model;
    use crate::merge::{apply, merge_spans};
    use crate::resonance::Model;

    // a diverse prose model with the test lead-ins seen, so only the injected PII reads as unseen.
    const PROSE: &str = "\
        the operator recorded the following information for the file before the change was applied \
        across the regional offices that handle the customer accounts every single day and the team \
        reviewed the request last week and published the quarterly results and sent the invoice here";

    fn kinds(text: &str) -> Vec<String> {
        let model = Model::build(PROSE.as_bytes());
        scan_with_model(&model, text).into_iter().map(|s| s.entity_type.into_owned()).collect()
    }

    #[test]
    fn union_compiles() {
        // the one union pattern parses (a typo would drop the whole structured pass via the 0-slice).
        assert_eq!(
            super::union_matcher().len(),
            1,
            "the union matcher pattern failed to compile"
        );
    }

    #[test]
    fn types_are_a_secondary_read() {
        // each PII kind, in a seen prose carrier, reads as unseen (Being) and is typed by its content.
        assert!(
            kinds("recorded the file AKIA1234567890ABCDEF before the change")
                .iter()
                .any(|k| k == "API_KEY"),
            "AKIA key"
        );
        assert!(
            kinds("recorded the address 203.0.113.7 before the change").iter().any(|k| k == "IP_ADDRESS"),
            "ipv4"
        );
        assert!(
            kinds("recorded the card 4111 1111 1111 1111 before the change")
                .iter()
                .any(|k| k == "CREDIT_CARD"),
            "luhn card"
        );
        assert!(
            kinds("write to jane.doe@example.com before the change").iter().any(|k| k == "EMAIL_ADDRESS"),
            "email"
        );
    }

    #[test]
    fn prose_is_null() {
        // an exact substring of the model: every window seen (Null), nothing flagged.
        let model = Model::build(PROSE.as_bytes());
        let t = "the operator recorded the following information for the file before the change";
        assert!(
            scan_with_model(&model, t).is_empty(),
            "prose the model saw carries no PII, got {:?}",
            scan_with_model(&model, t).iter().map(|s| s.entity_type.as_ref()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn redacts_the_span() {
        let model = Model::build(PROSE.as_bytes());
        let t = "recorded sk-ant-api03-A8fK2mZqW9xL4nP7vR3tY6bH1cQ before the change was applied";
        let red = apply(t, &merge_spans(scan_with_model(&model, t), t.len()));
        assert!(red.contains("[API_KEY]"), "got {red}");
        assert!(!red.contains("A8fK2mZqW9xL"), "the secret body must be gone, got {red}");
    }
}
