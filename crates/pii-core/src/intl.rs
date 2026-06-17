//! Pass 1c — international / multi-locale identifiers (deterministic, validated).
//!
//! Each recognizer is a candidate regex plus a checksum/structure validator, so — like the rest
//! of the deterministic tier — a match is only emitted when the value actually validates. This
//! keeps precision high even on bare digit runs. Score `1.0` for checksum-backed types, `0.8` for
//! the structure-only `URL`.
//!
//! Checksum-validated: `US_SSN`, `IBAN` (every IBAN country — the EU broadly), `UK_NHS`,
//! `ES_DNI`/`ES_NIE`, `FR_NIR`, `PL_PESEL`/`PL_NIP`, `NL_BSN`, `DE_STEUER_ID`, `IT_CF`, `KR_RRN`,
//! `SG_NRIC`, `CN_RIC`, `IN_PAN`/`IN_AADHAAR`, `JP_MYNUMBER`/`JP_CORP`, `TR_TCKN`, `TH_NID`,
//! `TW_NID`, `NZ_IRD`, `IL_ID`, `AE_EID`, `SA_ID` (+ `UK_NINO`/`URL` structural).
//! Structure-only, **context-gated** (no public checksum — only emitted near a keyword):
//! `ID_NIK` (Indonesia), `MY_NRIC` (Malaysia), `VN_CCCD` (Vietnam), `PH_TIN` (Philippines).
//! More locales are added by extending [`recognizers`] — the engine wiring does not change.
//! See `docs/INTL_PII_STRATEGY.md` for the consolidation sources + per-locale algorithms.

use std::sync::OnceLock;

use regex::{Regex, RegexSet};

use crate::merge::Span;

/// A single validated recognizer.
struct Recognizer {
    entity_type: &'static str,
    re: Regex,
    validate: fn(&str) -> bool,
    score: f32,
    /// If set, a hit is only emitted when this keyword pattern also matches within
    /// [`CONTEXT_WINDOW`] bytes of the candidate. Used for IDs with no checksum
    /// (bare digit runs) so they don't fire on every same-length number.
    context: Option<Regex>,
}

/// Bytes scanned either side of a candidate when a recognizer is context-gated.
const CONTEXT_WINDOW: usize = 40;

fn always(_: &str) -> bool {
    true
}

/// The recognizer set plus a `RegexSet` prefilter over all candidate patterns, so a single DFA
/// pass identifies which recognizers can match before any per-recognizer `find_iter`.
struct Registry {
    recs: Vec<Recognizer>,
    set: Option<RegexSet>,
}

#[allow(clippy::too_many_lines)] // a flat registry table reads better as one list
fn registry() -> &'static Registry {
    static R: OnceLock<Registry> = OnceLock::new();
    R.get_or_init(|| {
        let rec = |entity_type, re: &str, validate, score| {
            Regex::new(re).ok().map(|re| Recognizer {
                entity_type,
                re,
                validate,
                score,
                context: None,
            })
        };
        // context-gated: only fires near one of the keywords (case-insensitive).
        let ctx = |entity_type, re: &str, validate, score, kw: &str| {
            Regex::new(re)
                .ok()
                .zip(Regex::new(kw).ok())
                .map(|(re, c)| Recognizer {
                    entity_type,
                    re,
                    validate,
                    score,
                    context: Some(c),
                })
        };
        // Each entry is Option<Recognizer>; a bad regex is dropped rather than poisoning the set.
        let recs: Vec<Recognizer> = [
            // US Social Security Number (dashed/spaced) — area/group/serial range validation.
            rec("US_SSN", r"\b\d{3}[ -]\d{2}[ -]\d{4}\b", ssn_ok, 1.0),
            // IBAN — ISO 13616 mod-97. One recognizer covers every IBAN country.
            rec(
                "IBAN",
                r"\b[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]){11,30}\b",
                iban_ok,
                1.0,
            ),
            // UK NHS number — Modulus 11.
            rec("UK_NHS", r"\b\d{3}[ -]?\d{3}[ -]?\d{4}\b", nhs_ok, 1.0),
            // Spain DNI/NIF — control letter from `num mod 23`.
            rec("ES_DNI", r"\b\d{8}[A-Za-z]\b", dni_ok, 1.0),
            // Spain NIE — X/Y/Z prefix (0/1/2) then DNI letter algorithm.
            rec("ES_NIE", r"\b[XYZxyz]\d{7}[A-Za-z]\b", nie_ok, 1.0),
            // France NIR / INSEE — 15 digits, 2-digit key = 97 - (NIR13 mod 97).
            rec("FR_NIR", r"\b[12]\d{14}\b", nir_ok, 1.0),
            // Poland PESEL — 11 digits, weighted mod-10. Bare run -> context-gated.
            ctx("PL_PESEL", r"\b\d{11}\b", pesel_ok, 0.9, r"(?i)\bpesel\b"),
            // Poland NIP — 10 digits, weighted mod-11. Bare run -> context-gated.
            ctx(
                "PL_NIP",
                r"\b\d{10}\b|\b\d{3}-\d{3}-\d{2}-\d{2}\b|\b\d{3}-\d{2}-\d{2}-\d{3}\b",
                nip_ok,
                0.9,
                r"(?i)\bnip\b",
            ),
            // Netherlands BSN — 11-test (elfproef). Bare run -> context-gated.
            ctx("NL_BSN", r"\b\d{9}\b", bsn_ok, 0.9, r"(?i)\bbsn\b"),
            // Germany Steuer-ID — ISO 7064 MOD 11,10 + repeat structure. Bare run -> context-gated.
            ctx(
                "DE_STEUER_ID",
                r"\b\d{11}\b",
                de_idnr_ok,
                0.9,
                r"(?i)\b(?:steuer|idnr)\b",
            ),
            // Italy Codice Fiscale — per-char tables, mod-26 check letter.
            rec(
                "IT_CF",
                r"\b[A-Za-z]{6}\d{2}[A-Za-z]\d{2}[A-Za-z]\d{3}[A-Za-z]\b",
                codice_fiscale_ok,
                1.0,
            ),
            // South Korea RRN — 13 digits, weighted mod-11.
            rec("KR_RRN", r"\b\d{6}[ -]?\d{7}\b", rrn_ok, 1.0),
            // Singapore NRIC/FIN — weighted mod-11 -> check letter (M-series best-effort).
            rec(
                "SG_NRIC",
                r"\b[STFGMstfgm]\d{7}[A-Za-z]\b",
                sg_nric_ok,
                0.95,
            ),
            // China resident identity card — 18 chars, ISO 7064 MOD 11-2 (last may be `X`).
            rec("CN_RIC", r"\b\d{17}[\dXx]\b", cn_ric_ok, 1.0),
            // India PAN — structural `AAAAA9999A`.
            rec("IN_PAN", r"\b[A-Z]{5}\d{4}[A-Z]\b", pan_ok, 1.0),
            // India Aadhaar — 12 digits, Verhoeff. Verhoeff only catches 1/10 random runs, so the
            // bare pattern is context-gated (PAN's alphanumeric shape stays un-gated).
            ctx(
                "IN_AADHAAR",
                r"\b[2-9]\d{3}[ -]?\d{4}[ -]?\d{4}\b",
                aadhaar_ok,
                0.9,
                r"(?i)\b(?:aadhaar|aadhar|uidai)\b",
            ),
            // UK National Insurance number — prefix-letter rules, 6 digits, suffix A–D.
            rec(
                "UK_NINO",
                r"\b[A-CEGHJ-PR-TW-Z][A-CEGHJ-NPR-TW-Z][ ]?\d{2}[ ]?\d{2}[ ]?\d{2}[ ]?[A-D]\b",
                always,
                0.9,
            ),
            // Japan My Number — 12 digits, weighted mod-11. Bare run -> context-gated.
            ctx(
                "JP_MYNUMBER",
                r"\b\d{12}\b",
                jp_mynumber_ok,
                0.9,
                r"(?i)\b(?:my[ -]?number|individual number)\b",
            ),
            // Japan Corporate Number — 13 digits, leading check digit, mod-9. Bare run -> gated.
            ctx(
                "JP_CORP",
                r"\b\d{13}\b",
                jp_corp_ok,
                0.9,
                r"(?i)\b(?:corporate number|h(?:ou|o)jin)\b",
            ),
            // Turkey TC Kimlik No — 11 digits, two check digits. Bare run -> context-gated.
            ctx(
                "TR_TCKN",
                r"\b[1-9]\d{10}\b",
                tr_tckn_ok,
                0.9,
                r"(?i)\b(?:tckn|kimlik|t\.?c\.?)\b",
            ),
            // Thailand national ID — 13 digits, weighted mod-11.
            rec(
                "TH_NID",
                r"\b\d[ -]?\d{4}[ -]?\d{5}[ -]?\d{2}[ -]?\d\b",
                th_nid_ok,
                1.0,
            ),
            // Taiwan national ID — letter + 9 digits, weighted mod-10.
            rec("TW_NID", r"\b[A-Z][12]\d{8}\b", tw_nid_ok, 1.0),
            // New Zealand IRD — 8–9 digits, mod-11 + fallback weights. Bare run -> context-gated.
            ctx(
                "NZ_IRD",
                r"\b\d{2,3}[ -]?\d{3}[ -]?\d{3}\b",
                nz_ird_ok,
                0.9,
                r"(?i)\bird\b",
            ),
            // Israel Teudat Zehut — 9 digits, Luhn (zero-padded). Bare run -> context-gated.
            ctx(
                "IL_ID",
                r"\b\d{9}\b",
                il_id_ok,
                0.85,
                r"(?i)\b(?:teudat|zehut|israeli?)\b",
            ),
            // UAE Emirates ID (Arabic-locale) — 784 + 15 digits, Luhn (unofficial).
            rec(
                "AE_EID",
                r"\b784[ -]?\d{4}[ -]?\d{7}[ -]?\d\b",
                ae_eid_ok,
                1.0,
            ),
            // Saudi Arabia — 10 digits, lead 1/2, Luhn (unofficial). Bare run -> context-gated.
            ctx(
                "SA_ID",
                r"\b[12]\d{9}\b",
                sa_id_ok,
                0.85,
                r"(?i)\b(?:iqama|saudi|national id)\b",
            ),
            // ---- structure-only IDs (no public checksum): context-gated to hold precision ----
            // Indonesia NIK — 16 digits, embedded DDMMYY (day+40 = female).
            ctx(
                "ID_NIK",
                r"\b\d{16}\b",
                id_nik_ok,
                0.7,
                r"(?i)\b(?:nik|ktp)\b",
            ),
            // Malaysia NRIC/MyKad — 12 digits, embedded DOB, no checksum.
            ctx(
                "MY_NRIC",
                r"\b\d{6}-?\d{2}-?\d{4}\b",
                my_nric_ok,
                0.7,
                r"(?i)\b(?:nric|mykad|i/?c)\b",
            ),
            // Vietnam CCCD — 12 digits, province + century/gender, no checksum.
            ctx(
                "VN_CCCD",
                r"\b\d{12}\b",
                vn_cccd_ok,
                0.6,
                r"(?i)\b(?:cccd|cmnd|can cuoc)\b",
            ),
            // Philippines TIN — dashed, no public checksum.
            ctx(
                "PH_TIN",
                r"\b\d{3}-\d{3}-\d{3}(?:-\d{3,5})?\b",
                always,
                0.6,
                r"(?i)\btin\b",
            ),
            // URL — structure only (no checksum), lower score.
            rec(
                "URL",
                r#"\b(?:https?://|www\.)[^\s<>"'\)\]\}]+"#,
                always,
                0.8,
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        let set = RegexSet::new(recs.iter().map(|r| r.re.as_str())).ok();
        Registry { recs, set }
    })
}

/// Scan `text` for international identifiers, returning a validated [`Span`] per hit.
#[must_use]
pub fn scan(text: &str) -> Vec<Span> {
    let reg = registry();
    // One DFA pass: which recognizers can match anywhere in `text`.
    let present: Option<Vec<bool>> = reg.set.as_ref().map(|set| {
        let mut v = vec![false; reg.recs.len()];
        for i in set.matches(text) {
            v[i] = true;
        }
        v
    });
    let mut out = Vec::new();
    for (idx, r) in reg.recs.iter().enumerate() {
        // Skip recognizers whose candidate pattern doesn't occur at all (RegexSet prefilter).
        if let Some(p) = &present {
            if !p[idx] {
                continue;
            }
        }
        // A context-gated recognizer also needs its keyword somewhere in the text.
        if let Some(ctx) = &r.context {
            if !ctx.is_match(text) {
                continue;
            }
        }
        for m in r.re.find_iter(text) {
            if !(r.validate)(m.as_str()) {
                continue;
            }
            if let Some(ctx) = &r.context {
                if !context_hit(text, m.start(), m.end(), ctx) {
                    continue;
                }
            }
            out.push(Span::at(r.entity_type, m.start(), m.end(), r.score));
        }
    }
    out
}

/// `true` if `ctx` matches within `CONTEXT_WINDOW` bytes around `[start, end)`
/// (window clamped to char boundaries so arbitrary UTF-8 input is safe).
fn context_hit(text: &str, start: usize, end: usize, ctx: &Regex) -> bool {
    let mut lo = start.saturating_sub(CONTEXT_WINDOW);
    while lo > 0 && !text.is_char_boundary(lo) {
        lo -= 1;
    }
    let mut hi = (end + CONTEXT_WINDOW).min(text.len());
    while hi < text.len() && !text.is_char_boundary(hi) {
        hi += 1;
    }
    ctx.is_match(&text[lo..hi])
}

// --------------------------------------------------------------------------
// validators
// --------------------------------------------------------------------------

fn digits(s: &str) -> Vec<u32> {
    s.bytes()
        .filter(u8::is_ascii_digit)
        .map(|b| u32::from(b - b'0'))
        .collect()
}

/// US SSN: reject area `000`/`666`/`900–999`, group `00`, serial `0000`.
fn ssn_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 9 {
        return false;
    }
    let area = d[0] * 100 + d[1] * 10 + d[2];
    let group = d[3] * 10 + d[4];
    let serial = d[5] * 1000 + d[6] * 100 + d[7] * 10 + d[8];
    area != 0 && area != 666 && area < 900 && group != 0 && serial != 0
}

/// IBAN: ISO 13616 — move the first four chars to the end, map letters A=10…Z=35, take mod 97 == 1.
fn iban_ok(s: &str) -> bool {
    let raw: Vec<u8> = s
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|b| b.to_ascii_uppercase())
        .collect();
    if !(15..=34).contains(&raw.len()) {
        return false;
    }
    if !(raw[0].is_ascii_alphabetic()
        && raw[1].is_ascii_alphabetic()
        && raw[2].is_ascii_digit()
        && raw[3].is_ascii_digit())
    {
        return false;
    }
    let mut rem: u32 = 0;
    // process the rearranged string (body then the leading 4), digit by digit
    for &b in raw[4..].iter().chain(raw[..4].iter()) {
        if b.is_ascii_digit() {
            rem = (rem * 10 + u32::from(b - b'0')) % 97;
        } else {
            let v = u32::from(b - b'A') + 10; // 10..=35 -> two decimal digits
            rem = (rem * 100 + v) % 97;
        }
    }
    rem == 1
}

/// UK NHS number: Modulus 11 over the first 9 digits (weights 10..2); check digit 10 is invalid.
fn nhs_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 10 {
        return false;
    }
    let sum: u32 = (0..9).map(|i| d[i] * (10 - i as u32)).sum();
    let check = (11 - (sum % 11)) % 11;
    check != 10 && check == d[9]
}

/// Spain DNI/NIF control letter.
fn dni_ok(s: &str) -> bool {
    const TABLE: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";
    let b = s.as_bytes();
    if b.len() != 9 || !b[..8].iter().all(u8::is_ascii_digit) || !b[8].is_ascii_alphabetic() {
        return false;
    }
    let num: u32 = s[..8].parse().unwrap_or(u32::MAX);
    if num == u32::MAX {
        return false;
    }
    TABLE[(num % 23) as usize] == b[8].to_ascii_uppercase()
}

/// France NIR: 13-digit body, 2-digit key = 97 - (body mod 97).
fn nir_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 15 {
        return false;
    }
    let body = d[..13].iter().fold(0u64, |a, &x| a * 10 + u64::from(x));
    let key = 97 - (body % 97);
    key == u64::from(d[13] * 10 + d[14])
}

/// Poland PESEL: weighted mod-10.
fn pesel_ok(s: &str) -> bool {
    const W: [u32; 10] = [1, 3, 7, 9, 1, 3, 7, 9, 1, 3];
    let d = digits(s);
    if d.len() != 11 {
        return false;
    }
    let sum: u32 = (0..10).map(|i| d[i] * W[i]).sum();
    (10 - (sum % 10)) % 10 == d[10]
}

/// South Korea RRN: weighted mod-11.
fn rrn_ok(s: &str) -> bool {
    const W: [u32; 12] = [2, 3, 4, 5, 6, 7, 8, 9, 2, 3, 4, 5];
    let d = digits(s);
    if d.len() != 13 {
        return false;
    }
    let sum: u32 = (0..12).map(|i| d[i] * W[i]).sum();
    (11 - (sum % 11)) % 10 == d[12]
}

/// China resident identity card: ISO 7064 MOD 11-2 over the first 17 digits.
fn cn_ric_ok(s: &str) -> bool {
    const W: [u32; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
    const MAP: &[u8; 11] = b"10X98765432";
    let b: Vec<u8> = s.bytes().filter(u8::is_ascii_alphanumeric).collect();
    if b.len() != 18 || !b[..17].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let sum: u32 = (0..17).map(|i| u32::from(b[i] - b'0') * W[i]).sum();
    MAP[(sum % 11) as usize] == b[17].to_ascii_uppercase()
}

/// India PAN: structural `AAAAA9999A`.
fn pan_ok(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[..5].iter().all(u8::is_ascii_uppercase)
        && b[5..9].iter().all(u8::is_ascii_digit)
        && b[9].is_ascii_uppercase()
}

/// India Aadhaar: 12 digits, Verhoeff checksum (and may not start with 0 or 1).
fn aadhaar_ok(s: &str) -> bool {
    #[rustfmt::skip]
    const D: [[usize; 10]; 10] = [
        [0,1,2,3,4,5,6,7,8,9],[1,2,3,4,0,6,7,8,9,5],[2,3,4,0,1,7,8,9,5,6],
        [3,4,0,1,2,8,9,5,6,7],[4,0,1,2,3,9,5,6,7,8],[5,9,8,7,6,0,4,3,2,1],
        [6,5,9,8,7,1,0,4,3,2],[7,6,5,9,8,2,1,0,4,3],[8,7,6,5,9,3,2,1,0,4],
        [9,8,7,6,5,4,3,2,1,0],
    ];
    #[rustfmt::skip]
    const P: [[usize; 10]; 8] = [
        [0,1,2,3,4,5,6,7,8,9],[1,5,7,6,2,8,3,0,9,4],[5,8,0,3,7,9,6,1,4,2],
        [8,9,1,6,0,4,3,5,2,7],[9,4,5,3,1,2,6,8,7,0],[4,2,8,6,5,7,3,9,0,1],
        [2,7,9,3,8,0,6,4,1,5],[7,0,4,6,9,1,3,2,5,8],
    ];
    let d = digits(s);
    if d.len() != 12 || d[0] < 2 {
        return false;
    }
    let mut c = 0usize;
    for (i, &v) in d.iter().rev().enumerate() {
        c = D[c][P[i % 8][v as usize]];
    }
    c == 0
}

/// Japan My Number: 12 digits, weighted mod-11 check digit.
fn jp_mynumber_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 12 {
        return false;
    }
    let mut sum = 0u32;
    for n in 1..=11u32 {
        let q = if n <= 6 { n + 1 } else { n - 5 };
        sum += d[(11 - n) as usize] * q;
    }
    let r = sum % 11;
    let check = if r <= 1 { 0 } else { 11 - r };
    check == d[11]
}

/// Turkey TC Kimlik No: 11 digits, two derived check digits.
fn tr_tckn_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || d[0] == 0 {
        return false;
    }
    let odd = d[0] + d[2] + d[4] + d[6] + d[8];
    let even = d[1] + d[3] + d[5] + d[7];
    // +100 (>= max possible `even`) keeps it non-negative; 100 ≡ 0 (mod 10) so the result is unchanged.
    let d9 = (odd * 7 + 100 - even) % 10;
    let d10 = d[..10].iter().sum::<u32>() % 10;
    d9 == d[9] && d10 == d[10]
}

/// Thailand national ID: 13 digits, weighted mod-11.
fn th_nid_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 13 {
        return false;
    }
    let sum: u32 = (0..12).map(|i| d[i] * (13 - i as u32)).sum();
    (11 - (sum % 11)) % 10 == d[12]
}

/// Taiwan national ID: leading letter (mapped to a 2-digit code) + 9 digits, weighted mod-10.
fn tw_nid_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || !b[0].is_ascii_alphabetic() || !b[1..].iter().all(u8::is_ascii_digit) {
        return false;
    }
    let code: u32 = match b[0].to_ascii_uppercase() {
        b'A' => 10,
        b'B' => 11,
        b'C' => 12,
        b'D' => 13,
        b'E' => 14,
        b'F' => 15,
        b'G' => 16,
        b'H' => 17,
        b'I' => 34,
        b'J' => 18,
        b'K' => 19,
        b'L' => 20,
        b'M' => 21,
        b'N' => 22,
        b'O' => 35,
        b'P' => 23,
        b'Q' => 24,
        b'R' => 25,
        b'S' => 26,
        b'T' => 27,
        b'U' => 28,
        b'V' => 29,
        b'W' => 32,
        b'X' => 30,
        b'Y' => 31,
        b'Z' => 33,
        _ => return false,
    };
    let dg = digits(s);
    let mut sum = code / 10 + (code % 10) * 9;
    for (i, &v) in dg[..8].iter().enumerate() {
        sum += v * (8 - i as u32);
    }
    sum += dg[8]; // check digit, weight 1
    sum % 10 == 0
}

/// New Zealand IRD: 8–9 digits, weighted mod-11 with a fallback weight set.
fn nz_ird_ok(s: &str) -> bool {
    let mut d = digits(s);
    if d.len() == 8 {
        d.insert(0, 0);
    }
    if d.len() != 9 {
        return false;
    }
    let check = d[8];
    let calc = |w: [u32; 8]| -> u32 {
        let s: u32 = (0..8).map(|i| d[i] * w[i]).sum();
        let r = s % 11;
        if r == 0 {
            0
        } else {
            11 - r
        }
    };
    let c1 = calc([3, 2, 7, 6, 5, 4, 3, 2]);
    if c1 != 10 {
        return c1 == check;
    }
    let c2 = calc([7, 4, 3, 2, 5, 2, 7, 6]);
    c2 != 10 && c2 == check
}

/// Luhn (mod-10) over a digit slice.
fn luhn_valid(d: &[u32]) -> bool {
    let mut sum = 0u32;
    for (i, &v) in d.iter().rev().enumerate() {
        let mut v = v;
        if i % 2 == 1 {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
    }
    sum % 10 == 0
}

/// UAE Emirates ID: `784` + 15 digits total, Luhn (unofficial but widely used).
fn ae_eid_ok(s: &str) -> bool {
    let d = digits(s);
    d.len() == 15 && d[0] == 7 && d[1] == 8 && d[2] == 4 && luhn_valid(&d)
}

/// Israel Teudat Zehut: 9 digits, Luhn (zero-padded).
fn il_id_ok(s: &str) -> bool {
    let d = digits(s);
    d.len() == 9 && luhn_valid(&d)
}

/// Saudi national ID (lead `1`) / Iqama (lead `2`): 10 digits, Luhn (unofficial).
fn sa_id_ok(s: &str) -> bool {
    let d = digits(s);
    d.len() == 10 && (d[0] == 1 || d[0] == 2) && luhn_valid(&d)
}

const DNI_TABLE: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";

/// Spain NIE: X/Y/Z prefix maps to 0/1/2, then the DNI control letter.
fn nie_ok(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 9 || !b[1..8].iter().all(u8::is_ascii_digit) || !b[8].is_ascii_alphabetic() {
        return false;
    }
    let prefix = match b[0].to_ascii_uppercase() {
        b'X' => 0,
        b'Y' => 1,
        b'Z' => 2,
        _ => return false,
    };
    let seven: u32 = s[1..8].parse().unwrap_or(u32::MAX);
    if seven == u32::MAX {
        return false;
    }
    let num = prefix * 10_000_000 + seven;
    DNI_TABLE[(num % 23) as usize] == b[8].to_ascii_uppercase()
}

/// Poland NIP: weighted mod-11 over the first 9 digits.
fn nip_ok(s: &str) -> bool {
    const W: [u32; 9] = [6, 5, 7, 2, 3, 4, 5, 6, 7];
    let d = digits(s);
    if d.len() != 10 {
        return false;
    }
    let check = (0..9).map(|i| d[i] * W[i]).sum::<u32>() % 11;
    check != 10 && check == d[9]
}

/// Netherlands BSN: 11-test (elfproef). `Σ weight·digit (mod 11) == last digit`, where the
/// weights are 9..2 over the first eight digits (the last digit's −1 weight folded into the test).
fn bsn_ok(s: &str) -> bool {
    const W: [u32; 8] = [9, 8, 7, 6, 5, 4, 3, 2];
    let mut d = digits(s);
    if d.len() == 8 {
        d.insert(0, 0);
    }
    if d.len() != 9 {
        return false;
    }
    let sum: u32 = (0..8).map(|i| d[i] * W[i]).sum();
    d.iter().any(|&x| x != 0) && sum % 11 == d[8]
}

/// Germany Steuer-ID (IdNr): ISO 7064 MOD 11,10 check digit + the "one repeated digit" structure.
fn de_idnr_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 11 || d[0] == 0 {
        return false;
    }
    // ISO 7064 MOD 11,10 over the first 10 digits -> expected check digit.
    let mut p = 10u32;
    for &digit in &d[..10] {
        let mut sum = (digit + p) % 10;
        if sum == 0 {
            sum = 10;
        }
        p = (sum * 2) % 11;
    }
    if (11 - p) % 10 != d[10] {
        return false;
    }
    // Among the first 10 digits exactly one value occurs 2–3 times (rest once).
    let mut counts = [0u32; 10];
    for &digit in &d[..10] {
        counts[digit as usize] += 1;
    }
    counts.iter().filter(|&&c| c >= 2).count() == 1 && counts.iter().all(|&c| c <= 3)
}

/// Italy Codice Fiscale: per-character odd/even value tables over the first 15 chars, mod-26 letter.
fn codice_fiscale_ok(s: &str) -> bool {
    const ODD: [u32; 26] = [
        1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25, 24,
        23,
    ];
    let up = s.to_ascii_uppercase();
    let b = up.as_bytes();
    if b.len() != 16 || !b.iter().all(u8::is_ascii_alphanumeric) {
        return false;
    }
    let odd = |c: u8| -> u32 {
        if c.is_ascii_digit() {
            ODD[(c - b'0') as usize]
        } else {
            ODD[(c - b'A') as usize]
        }
    };
    let even = |c: u8| -> u32 {
        if c.is_ascii_digit() {
            u32::from(c - b'0')
        } else {
            u32::from(c - b'A')
        }
    };
    let mut sum = 0u32;
    for (i, &c) in b[..15].iter().enumerate() {
        sum += if i % 2 == 0 { odd(c) } else { even(c) };
    }
    b'A' + (sum % 26) as u8 == b[15]
}

/// Singapore NRIC/FIN: weighted mod-11 -> check letter. S/T and F/G tables are confirmed; the
/// M-series table is unofficial, so M is accepted structurally (check letter not enforced).
fn sg_nric_ok(s: &str) -> bool {
    const W: [u32; 7] = [2, 7, 6, 5, 4, 3, 2];
    let b = s.as_bytes();
    if b.len() != 9 || !b[1..8].iter().all(u8::is_ascii_digit) || !b[8].is_ascii_alphabetic() {
        return false;
    }
    let prefix = b[0].to_ascii_uppercase();
    let (offset, table): (u32, &[u8; 11]) = match prefix {
        b'S' => (0, b"JZIHGFEDCBA"),
        b'T' => (4, b"JZIHGFEDCBA"),
        b'F' => (0, b"XWUTRQPNMLK"),
        b'G' => (4, b"XWUTRQPNMLK"),
        b'M' => return true, // unofficial table — structural acceptance only
        _ => return false,
    };
    let sum = offset
        + (0..7)
            .map(|i| u32::from(b[i + 1] - b'0') * W[i])
            .sum::<u32>();
    table[(sum % 11) as usize] == b[8].to_ascii_uppercase()
}

/// Japan Corporate Number: 13 digits; the leading digit is a mod-9 check over the trailing 12.
fn jp_corp_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 13 {
        return false;
    }
    let body = &d[1..13];
    let mut sum = 0u32;
    for n in 1..=12usize {
        let w = if n % 2 == 1 { 2 } else { 1 };
        sum += body[12 - n] * w;
    }
    9 - (sum % 9) == d[0]
}

/// Indonesia NIK: 16 digits with an embedded `DDMMYY` birth date (day + 40 for females).
fn id_nik_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 16 {
        return false;
    }
    let dd = d[6] * 10 + d[7];
    let mm = d[8] * 10 + d[9];
    let day = if dd > 40 { dd - 40 } else { dd };
    (1..=31).contains(&day) && (1..=12).contains(&mm)
}

/// Malaysia NRIC/MyKad: 12 digits, embedded `YYMMDD` birth date (no checksum).
fn my_nric_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 12 {
        return false;
    }
    let mm = d[2] * 10 + d[3];
    let dd = d[4] * 10 + d[5];
    (1..=12).contains(&mm) && (1..=31).contains(&dd)
}

/// Vietnam CCCD: 12 digits, first 3 a province code 001–096 (no checksum).
fn vn_cccd_ok(s: &str) -> bool {
    let d = digits(s);
    if d.len() != 12 {
        return false;
    }
    let prov = d[0] * 100 + d[1] * 10 + d[2];
    (1..=96).contains(&prov)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)] // round-trip vectors build/assert with unwrap+panic
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<&'static str> {
        registry()
            .recs
            .iter()
            .filter(|r| r.re.find_iter(text).any(|m| (r.validate)(m.as_str())))
            .map(|r| r.entity_type)
            .collect()
    }

    #[test]
    fn iban_valid_and_invalid() {
        assert!(iban_ok("GB82 WEST 1234 5698 7654 32"));
        assert!(iban_ok("DE89370400440532013000"));
        assert!(!iban_ok("GB82 WEST 1234 5698 7654 33")); // bad check digits
        assert!(kinds("pay to GB82 WEST 1234 5698 7654 32 today").contains(&"IBAN"));
    }

    #[test]
    fn ssn_ranges() {
        assert!(ssn_ok("123-45-6789"));
        assert!(!ssn_ok("000-45-6789"));
        assert!(!ssn_ok("666-45-6789"));
        assert!(!ssn_ok("900-45-6789"));
        assert!(!ssn_ok("123-00-6789"));
    }

    #[test]
    fn nhs_check_digit() {
        assert!(nhs_ok("943 476 5919")); // canonical valid NHS example
        assert!(!nhs_ok("943 476 5918"));
    }

    #[test]
    fn spain_dni() {
        assert!(dni_ok("12345678Z"));
        assert!(!dni_ok("12345678A"));
    }

    #[test]
    fn india_pan() {
        assert!(pan_ok("ABCDE1234F"));
        assert!(!pan_ok("ABCDE12345"));
    }

    #[test]
    fn url_detected() {
        assert!(kinds("see https://example.com/path?x=1 for more").contains(&"URL"));
        assert!(kinds("visit www.example.org now").contains(&"URL"));
    }

    // round-trip tests: build a valid value, then assert the validator accepts it.
    #[test]
    fn pesel_roundtrip() {
        const W: [u32; 10] = [1, 3, 7, 9, 1, 3, 7, 9, 1, 3];
        let base = [4, 4, 0, 5, 1, 4, 0, 1, 4, 5];
        let sum: u32 = (0..10).map(|i| base[i] * W[i]).sum();
        let check = (10 - (sum % 10)) % 10;
        let s: String = base
            .iter()
            .chain(std::iter::once(&check))
            .map(|d| char::from_digit(*d, 10).unwrap())
            .collect();
        assert!(pesel_ok(&s), "built {s}");
    }

    #[test]
    fn korea_rrn_roundtrip() {
        const W: [u32; 12] = [2, 3, 4, 5, 6, 7, 8, 9, 2, 3, 4, 5];
        let base = [9, 0, 0, 1, 0, 1, 1, 2, 3, 4, 5, 6];
        let sum: u32 = (0..12).map(|i| base[i] * W[i]).sum();
        let check = (11 - (sum % 11)) % 10;
        let s: String = base
            .iter()
            .chain(std::iter::once(&check))
            .map(|d| char::from_digit(*d, 10).unwrap())
            .collect();
        assert!(rrn_ok(&s), "built {s}");
    }

    #[test]
    fn china_ric_roundtrip() {
        const W: [u32; 17] = [7, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
        const MAP: &[u8; 11] = b"10X98765432";
        let base = [1, 1, 0, 1, 0, 5, 1, 9, 4, 9, 1, 2, 3, 1, 0, 0, 2];
        let sum: u32 = (0..17).map(|i| base[i] * W[i]).sum();
        let mut s: String = base
            .iter()
            .map(|d| char::from_digit(*d, 10).unwrap())
            .collect();
        s.push(MAP[(sum % 11) as usize] as char);
        assert!(cn_ric_ok(&s), "built {s}");
    }

    #[test]
    fn france_nir_roundtrip() {
        let body: u64 = 1_841_275_108_005;
        let key = 97 - (body % 97);
        let s = format!("{body:013}{key:02}");
        assert_eq!(s.len(), 15);
        assert!(nir_ok(&s), "built {s}");
    }

    /// Build a value, compute its check digit with the SAME formula, then assert the
    /// validator accepts it and rejects a perturbed copy. Guards against weight/index slips.
    fn assert_self_consistent(valid: &str, mutated: &str, f: fn(&str) -> bool) {
        assert!(f(valid), "expected valid: {valid}");
        assert!(!f(mutated), "expected invalid: {mutated}");
    }

    #[test]
    fn thailand_roundtrip() {
        let base = [1, 1, 0, 1, 7, 0, 0, 3, 0, 1, 2, 3];
        let sum: u32 = (0..12).map(|i| base[i] * (13 - i as u32)).sum();
        let check = (11 - (sum % 11)) % 10;
        let mut s: String = base
            .iter()
            .map(|d| char::from_digit(*d, 10).unwrap())
            .collect();
        s.push(char::from_digit(check, 10).unwrap());
        assert_self_consistent(&s, &format!("{}{}", &s[..12], (check + 1) % 10), th_nid_ok);
    }

    #[test]
    fn turkey_roundtrip() {
        let mut d = [1u32, 0, 2, 0, 3, 0, 4, 0, 5, 0, 0];
        let odd = d[0] + d[2] + d[4] + d[6] + d[8];
        let even = d[1] + d[3] + d[5] + d[7];
        d[9] = (odd * 7 + 100 - even) % 10;
        d[10] = d[..10].iter().sum::<u32>() % 10;
        let s: String = d
            .iter()
            .map(|x| char::from_digit(*x, 10).unwrap())
            .collect();
        assert!(tr_tckn_ok(&s), "built {s}");
        assert!(!tr_tckn_ok(&format!("{}{}", &s[..10], (d[10] + 1) % 10)));
    }

    #[test]
    fn japan_mynumber_roundtrip() {
        let mut d = [3u32, 1, 2, 6, 0, 5, 4, 0, 0, 9, 1, 0];
        let mut sum = 0u32;
        for n in 1..=11u32 {
            let q = if n <= 6 { n + 1 } else { n - 5 };
            sum += d[(11 - n) as usize] * q;
        }
        let r = sum % 11;
        d[11] = if r <= 1 { 0 } else { 11 - r };
        let s: String = d
            .iter()
            .map(|x| char::from_digit(*x, 10).unwrap())
            .collect();
        assert!(jp_mynumber_ok(&s), "built {s}");
    }

    #[test]
    fn taiwan_roundtrip() {
        // A Taiwan ID is a letter + 9 digits. "A123456789" is a canonical valid example.
        assert!(tw_nid_ok("A123456789"));
        assert!(!tw_nid_ok("A123456788"));
        // letter A (code 10) + 8 digits, then solve the check digit.
        let head = "A12345678";
        for c in 0..10u32 {
            let cand = format!("{head}{c}");
            if tw_nid_ok(&cand) {
                assert!(!tw_nid_ok(&format!("{head}{}", (c + 1) % 10)));
                return;
            }
        }
        panic!("no valid Taiwan check digit found for {head}");
    }

    #[test]
    fn nz_ird_roundtrip() {
        let base = [4u32, 9, 0, 9, 8, 5, 7, 6];
        let s: u32 = (0..8).map(|i| base[i] * [3, 2, 7, 6, 5, 4, 3, 2][i]).sum();
        let r = s % 11;
        let check = if r == 0 { 0 } else { 11 - r };
        if check != 10 {
            let num: String = base
                .iter()
                .chain(std::iter::once(&check))
                .map(|d| char::from_digit(*d, 10).unwrap())
                .collect();
            assert!(nz_ird_ok(&num), "built {num}");
        }
    }

    #[test]
    fn uae_eid_roundtrip() {
        let mut d = vec![7u32, 8, 4, 1, 9, 8, 7, 1, 2, 3, 4, 5, 6, 7, 0];
        // fix the last digit to satisfy Luhn
        for last in 0..10u32 {
            d[14] = last;
            let s: String = d
                .iter()
                .map(|x| char::from_digit(*x, 10).unwrap())
                .collect();
            if ae_eid_ok(&s) {
                assert!(ae_eid_ok(&s));
                return;
            }
        }
        panic!("no valid UAE check digit");
    }

    #[test]
    fn aadhaar_roundtrip() {
        // Verhoeff check-digit generation (inverse table) for an 11-digit base.
        const INV: [usize; 10] = [0, 4, 3, 2, 1, 5, 6, 7, 8, 9];
        #[rustfmt::skip]
        const D: [[usize; 10]; 10] = [
            [0,1,2,3,4,5,6,7,8,9],[1,2,3,4,0,6,7,8,9,5],[2,3,4,0,1,7,8,9,5,6],
            [3,4,0,1,2,8,9,5,6,7],[4,0,1,2,3,9,5,6,7,8],[5,9,8,7,6,0,4,3,2,1],
            [6,5,9,8,7,1,0,4,3,2],[7,6,5,9,8,2,1,0,4,3],[8,7,6,5,9,3,2,1,0,4],
            [9,8,7,6,5,4,3,2,1,0],
        ];
        #[rustfmt::skip]
        const P: [[usize; 10]; 8] = [
            [0,1,2,3,4,5,6,7,8,9],[1,5,7,6,2,8,3,0,9,4],[5,8,0,3,7,9,6,1,4,2],
            [8,9,1,6,0,4,3,5,2,7],[9,4,5,3,1,2,6,8,7,0],[4,2,8,6,5,7,3,9,0,1],
            [2,7,9,3,8,0,6,4,1,5],[7,0,4,6,9,1,3,2,5,8],
        ];
        let base = [2usize, 3, 4, 1, 9, 8, 7, 6, 5, 0, 1]; // 11 digits, leading >=2
        let mut c = 0usize;
        for (i, &v) in base.iter().rev().enumerate() {
            c = D[c][P[(i + 1) % 8][v]];
        }
        let check = INV[c];
        let s: String = base
            .iter()
            .chain(std::iter::once(&check))
            .map(|d| char::from_digit(*d as u32, 10).unwrap())
            .collect();
        assert!(aadhaar_ok(&s), "built {s}");
        assert!(!aadhaar_ok(&format!("{}{}", &s[..11], (check + 1) % 10)));
    }

    fn scan_types(text: &str) -> Vec<String> {
        scan(text)
            .into_iter()
            .map(|s| s.entity_type.into_owned())
            .collect()
    }

    #[test]
    fn spain_nie() {
        assert!(nie_ok("X1234567L"));
        assert!(!nie_ok("X1234567A"));
    }

    #[test]
    fn netherlands_bsn() {
        assert!(bsn_ok("111222333")); // valid 11-test
        assert!(!bsn_ok("111222334"));
    }

    #[test]
    fn germany_steuer_id() {
        assert!(de_idnr_ok("86095742719")); // canonical BZSt example
        assert!(!de_idnr_ok("86095742718"));
    }

    #[test]
    fn singapore_nric() {
        assert!(sg_nric_ok("S1234567D"));
        assert!(!sg_nric_ok("S1234567A"));
        assert!(sg_nric_ok("M1234567X")); // M-series accepted structurally
    }

    #[test]
    fn israel_id() {
        assert!(il_id_ok("123456782")); // Luhn-valid
        assert!(!il_id_ok("123456783"));
    }

    #[test]
    fn poland_nip_roundtrip() {
        const W: [u32; 9] = [6, 5, 7, 2, 3, 4, 5, 6, 7];
        let base = [8, 1, 1, 2, 1, 8, 9, 8, 7];
        let check = (0..9).map(|i| base[i] * W[i]).sum::<u32>() % 11;
        if check != 10 {
            let s: String = base
                .iter()
                .chain(std::iter::once(&check))
                .map(|d| char::from_digit(*d, 10).unwrap())
                .collect();
            assert!(nip_ok(&s), "built {s}");
        }
    }

    #[test]
    fn saudi_roundtrip() {
        for last in 0..10u32 {
            let s = format!("100000000{last}");
            if sa_id_ok(&s) {
                assert!(s.starts_with('1'));
                return;
            }
        }
        panic!("no valid Saudi check digit");
    }

    #[test]
    fn japan_corp_roundtrip() {
        let body = [1u32, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2];
        let mut sum = 0u32;
        for n in 1..=12usize {
            let w = if n % 2 == 1 { 2 } else { 1 };
            sum += body[12 - n] * w;
        }
        let check = 9 - (sum % 9);
        let s: String = std::iter::once(&check)
            .chain(body.iter())
            .map(|d| char::from_digit(*d, 10).unwrap())
            .collect();
        assert!(jp_corp_ok(&s), "built {s}");
    }

    #[test]
    fn italy_codice_fiscale_roundtrip() {
        // build a structurally-valid 15-char head, compute its mod-26 check letter independently.
        const ODD: [u32; 26] = [
            1, 0, 5, 7, 9, 13, 15, 17, 19, 21, 2, 4, 18, 20, 11, 3, 6, 8, 12, 14, 16, 10, 22, 25,
            24, 23,
        ];
        let head = b"RSSMRA85T10A562";
        let mut sum = 0u32;
        for (i, &c) in head.iter().enumerate() {
            let v = if c.is_ascii_digit() {
                if i % 2 == 0 {
                    ODD[(c - b'0') as usize]
                } else {
                    u32::from(c - b'0')
                }
            } else if i % 2 == 0 {
                ODD[(c - b'A') as usize]
            } else {
                u32::from(c - b'A')
            };
            sum += v;
        }
        let check = (b'A' + (sum % 26) as u8) as char;
        let cf = format!("RSSMRA85T10A562{check}");
        assert!(codice_fiscale_ok(&cf), "built {cf}");
        assert!(scan_types(&format!("CF: {cf}")).contains(&"IT_CF".to_string()));
    }

    #[test]
    fn context_gating_for_structureonly_ids() {
        // Indonesia NIK validates structurally but only emits near a keyword.
        let nik = "3201014501020003";
        assert!(id_nik_ok(nik));
        assert!(scan_types(&format!("NIK {nik} verified")).contains(&"ID_NIK".to_string()));
        assert!(!scan_types(&format!("order {nik} shipped")).contains(&"ID_NIK".to_string()));
    }
}
