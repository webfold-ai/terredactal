//! Pass 2 — contextual NER via a GLiNER-PII ONNX model, through the `gline-rs` engine
//! (crate `gline-rs`; the library is imported as `gliner`).
//!
//! `GLiNER` is a zero-shot NER model: you give it the text plus a list of entity *labels* to look
//! for and it returns spans. We feed it a fixed PII label set (PERSON, ADDRESS, ORGANIZATION,
//! `DATE_OF_BIRTH`, …) — the contextual things regex/checksum can't catch — and score the hits at
//! ~0.6 so the deterministic pass wins on overlap.
//!
//! API CAVEAT — `gline-rs` is young and its public surface has moved across releases. As of
//! v1.x the shape is, roughly:
//!
//! ```ignore
//! use orp::params::RuntimeParameters;
//! use gliner::model::{GLiNER, input::text::TextInput, params::Parameters};
//! use gliner::model::pipeline::token::TokenMode;        // or pipeline::span::SpanMode
//! let m = GLiNER::<TokenMode>::new(Parameters::default(), RuntimeParameters::default(),
//!                                  "tokenizer.json", "model.onnx")?;
//! let out = m.inference(TextInput::from_str(&[text], &labels)?)?;
//! for spans in out.spans { for s in spans { /* s.text(), s.class(), s.probability(), s.offsets() */ } }
//! ```
//!
//! If a bump breaks compilation, the call sites to revisit are [`NerEngine::load`] and
//! [`NerEngine::scan`] (everything `gline-rs`-specific is in this module, behind the `ner`
//! feature). The whole pass is also env-gated (`PII_NER`) and fail-soft — see [`crate::Engine`].
//!
//! Build without the `ner` feature for a regex/checksum-only crate (no ONNX runtime, no model
//! download): `cargo build -p pii-core --no-default-features`.

use crate::merge::Span;

/// PII entity labels to ask `GLiNER` for. Lower-cased natural-language labels work best with `GLiNER`;
/// the matching upper-snake-case `entity_type` emitted in findings is in [`normalize_entity`].
/// Deliberately *excludes* the things the regex/checksum pass already nails (email, phone, IP,
/// credit card, TFN, ABN, ACN, Medicare) to avoid double-detecting them with a weaker score.
/// `"location"` (cities, regions, countries; emitted as `LOCATION`) is separate from
/// `"street address"` (emitted as `ADDRESS`).
pub const DEFAULT_LABELS: &[&str] = &[
    "person name",
    "location",
    "street address",
    "organization",
    "date of birth",
    "passport number",
    "driver licence number",
    "bank account number",
    "username",
    "password",
];

/// Default GLiNER-PII model on the Hugging Face Hub. Apache-2.0, ~60 PII categories, CPU-friendly.
/// Alternative: `urchade/gliner_multi_pii-v1`.
pub const DEFAULT_MODEL_ID: &str = "knowledgator/gliner-pii-base-v1.0";

/// The model's probability cut-off. See `NerConfig::threshold`.
pub const DEFAULT_THRESHOLD: f32 = 0.4;

/// Where/what to load.
#[derive(Debug, Clone)]
pub struct NerConfig {
    /// Hugging Face model repo id (downloaded on first run to the HF cache, or pre-mounted).
    pub model_id: String,
    /// Entity labels to detect.
    pub labels: Vec<String>,
    /// Confidence assigned to NER hits in the merged output.
    pub score: f32,
    /// Probability the model must reach for a span to be returned (`GLiNER`'s own cut-off,
    /// `PII_NER_THRESHOLD`). `gline-rs` defaults to 0.5.
    pub threshold: f32,
}

impl Default for NerConfig {
    fn default() -> Self {
        Self {
            model_id: DEFAULT_MODEL_ID.to_owned(),
            labels: DEFAULT_LABELS.iter().map(|s| (*s).to_owned()).collect(),
            score: 0.6,
            threshold: DEFAULT_THRESHOLD,
        }
    }
}

impl NerConfig {
    /// `PII_MODEL_ID` overrides the model repo; `PII_LABELS` (comma-separated) overrides the
    /// label set; `PII_NER_THRESHOLD` (0 < t < 1) the model's probability cut-off. `HF_TOKEN` (read by `hf-hub`/`gline-rs`) gates private/rate-limited downloads.
    #[must_use]
    pub fn from_env() -> Self {
        let mut c = Self::default();
        if let Ok(m) = std::env::var("PII_MODEL_ID") {
            let m = m.trim();
            if !m.is_empty() {
                m.clone_into(&mut c.model_id);
            }
        }
        if let Ok(l) = std::env::var("PII_LABELS") {
            let labels: Vec<String> = l
                .split(',')
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
                .collect();
            if !labels.is_empty() {
                c.labels = labels;
            }
        }
        if let Some(t) = std::env::var("PII_NER_THRESHOLD")
            .ok()
            .and_then(|t| t.trim().parse::<f32>().ok())
            .filter(|t| *t > 0.0 && *t < 1.0)
        {
            c.threshold = t;
        }
        c
    }
}

/// Map a `GLiNER` label (or class string) onto the upper-snake-case `entity_type` the contract uses.
#[must_use]
pub fn normalize_entity(label: &str) -> String {
    match label.trim().to_ascii_lowercase().as_str() {
        "person name" | "person" | "name" | "full name" => "PERSON".to_owned(),
        "location" | "city" | "country" | "state" | "region" | "place" => "LOCATION".to_owned(),
        "street address" | "address" | "postal address" => "ADDRESS".to_owned(),
        "organization" | "organisation" | "org" | "company" => "ORGANIZATION".to_owned(),
        "date of birth" | "dob" | "birthdate" | "birth date" => "DATE_OF_BIRTH".to_owned(),
        "passport number" | "passport" => "PASSPORT_NUMBER".to_owned(),
        "driver licence number"
        | "driver license number"
        | "driver licence"
        | "drivers licence" => "DRIVER_LICENCE".to_owned(),
        "bank account number" | "bank account" | "iban" | "bsb" => "BANK_ACCOUNT".to_owned(),
        "username" | "user name" | "handle" => "USERNAME".to_owned(),
        "password" | "passphrase" => "PASSWORD".to_owned(),
        other => other.to_ascii_uppercase().replace([' ', '-'], "_"),
    }
}

/// Most word-level tokens one `GLiNER` forward pass should see. `gline-rs` truncates its input at
/// 512 words (`Parameters::max_length`) and silently drops the rest, so longer texts are cut into
/// chunks of at most this many tokens and each chunk is scored on its own.
pub const CHUNK_TOKENS: usize = 300;

/// Word-level tokens the way `gline-rs` splits them (`\w+(?:[-_]\w+)*|\S`): an alphanumeric run,
/// possibly joined by single `-`/`_`, is one token and every other non-space char is one token.
fn token_ends(text: &str) -> Vec<usize> {
    let mut ends = Vec::new();
    let mut it = text.char_indices().peekable();
    while let Some((i, c)) = it.next() {
        if c.is_whitespace() {
            continue;
        }
        let mut end = i + c.len_utf8();
        if c.is_alphanumeric() || c == '_' {
            while let Some(&(j, d)) = it.peek() {
                let joiner = (d == '-' || d == '_') && {
                    let rest = &text[j + d.len_utf8()..];
                    rest.chars()
                        .next()
                        .is_some_and(|n| n.is_alphanumeric() || n == '_')
                };
                if d.is_alphanumeric() || d == '_' || joiner {
                    end = j + d.len_utf8();
                    it.next();
                } else {
                    break;
                }
            }
        }
        ends.push(end);
    }
    ends
}

/// Split `text` into byte ranges of at most `max_tokens` word tokens, cutting at a line break when
/// one falls in the second half of the chunk, else at a token boundary. A text that fits is one
/// range covering all of it.
#[must_use]
pub fn chunk_ranges(text: &str, max_tokens: usize) -> Vec<(usize, usize)> {
    let max_tokens = max_tokens.max(1);
    let ends = token_ends(text);
    if ends.len() <= max_tokens {
        return vec![(0, text.len())];
    }
    let mut ranges = Vec::new();
    let mut start = 0usize; // byte offset of the chunk start
    let mut first = 0usize; // index of the first token in the chunk
    while ends.len() - first > max_tokens {
        let hard = ends[first + max_tokens - 1]; // end of the last token that fits
                                                 // prefer the last line break inside the second half of the chunk
        let half = ends[first + max_tokens / 2];
        let cut = text[half..hard]
            .rfind('\n')
            .map_or(hard, |nl| half + nl + 1);
        let cut = if cut > start { cut } else { hard };
        ranges.push((start, cut));
        start = cut;
        first = ends.partition_point(|&e| e <= cut);
    }
    ranges.push((start, text.len()));
    ranges
}

/// Words that can stand before a person's name without being part of it. A model span that starts
/// with one of these (followed by more text) is cut back to the name itself: "Dr Emily Carter" is
/// reported as "Emily Carter". Compared case-insensitively, with or without a trailing full stop.
const HONORIFICS: &[&str] = &[
    "dr",
    "mr",
    "mrs",
    "ms",
    "miss",
    "mx",
    "prof",
    "professor",
    "sir",
    "dame",
    "judge",
    "hon",
    "rev",
    "reverend",
    "fr",
    "sister",
    "nurse",
    "aunty",
    "auntie",
    "uncle",
    "elder",
    "madam",
    "lord",
    "lady",
];

/// Common nouns a model sometimes tags as a place ("the front desk", "at home", "the office"). A
/// `LOCATION` span made only of these words is not a named place and is dropped.
const GENERIC_PLACE_WORDS: &[&str] = &[
    "area",
    "building",
    "city",
    "country",
    "countryside",
    "desk",
    "front",
    "home",
    "house",
    "hospital",
    "lake",
    "ocean",
    "office",
    "place",
    "reception",
    "river",
    "room",
    "school",
    "sea",
    "state",
    "town",
    "village",
    "work",
    "workplace",
];

/// Facility words that follow a place name without being part of it ("the Dandenong depot"); cut
/// from the end of a `LOCATION` span when a capitalised name remains.
const FACILITY_WORDS: &[&str] = &[
    "branch",
    "clinic",
    "depot",
    "factory",
    "hospital",
    "office",
    "shop",
    "site",
    "store",
    "warehouse",
];

/// Words that end a road name.
const STREET_WORDS: &[&str] = &[
    "avenue",
    "ave",
    "boulevard",
    "crescent",
    "court",
    "drive",
    "highway",
    "hwy",
    "lane",
    "parade",
    "place",
    "road",
    "rd",
    "street",
    "st",
    "terrace",
    "way",
];

/// A road named on its own: two or three words, no digit anywhere, a street word last
/// ("Victoria Road"). With a house number it is an address and stays one.
fn is_bare_street(value: &str) -> bool {
    let words = word_ranges(value);
    (2..=3).contains(&words.len())
        && !value.chars().any(|c| c.is_ascii_digit())
        && words
            .last()
            .is_some_and(|&(a, b)| STREET_WORDS.contains(&bare_word(&value[a..b]).as_str()))
        && words
            .iter()
            .all(|&(a, _)| value[a..].chars().next().is_some_and(char::is_uppercase))
}

/// Titles that make the capitalised word(s) after them a person's name ("Dear Mr Hargreaves").
const NAME_TITLES: &[&str] = &[
    "dr",
    "mr",
    "mrs",
    "ms",
    "miss",
    "mx",
    "prof",
    "professor",
    "sir",
    "dame",
    "judge",
    "rev",
    "reverend",
];

/// Names introduced by a title: `Dr Emily Carter`, `Mrs Patterson,` -> the name after the title (one to
/// three capitalised words, no title included, trailing punctuation left out). The model misses a lone
/// surname after a title surprisingly often, and a title followed by a capitalised word is a name
/// almost every time. Returns byte ranges into `text`.
#[must_use]
pub fn title_name_spans(text: &str) -> Vec<(usize, usize)> {
    let words: Vec<(usize, usize)> = word_ranges(text);
    let name_like = |&(a, b): &(usize, usize)| -> Option<(usize, usize)> {
        let w = &text[a..b];
        let core = w.trim_end_matches(|c: char| !c.is_alphanumeric());
        let ok = core.chars().next().is_some_and(char::is_uppercase)
            && core.chars().count() >= 2
            && core
                .chars()
                .all(|c| c.is_alphabetic() || c == '-' || c == '\'' || c == '\u{2019}')
            && !NAME_TITLES.contains(&bare_word(core).as_str());
        ok.then_some((a, a + core.len()))
    };
    let is_title = |&(a, b): &(usize, usize)| {
        let w = &text[a..b];
        w.chars().next().is_some_and(char::is_uppercase)
            && w.trim_end_matches('.').chars().all(char::is_alphabetic)
            && NAME_TITLES.contains(&bare_word(w).as_str())
    };
    let mut out = Vec::new();
    let mut idx = 0;
    while idx < words.len() {
        if !is_title(&words[idx]) {
            idx += 1;
            continue;
        }
        let mut first_name = idx + 1;
        while first_name < words.len() && is_title(&words[first_name]) {
            first_name += 1;
        }
        let mut name: Option<(usize, usize)> = None;
        let mut cursor = first_name;
        while cursor < words.len() && cursor < first_name + 3 {
            let Some((from, upto)) = name_like(&words[cursor]) else {
                break;
            };
            name = Some((name.map_or(from, |n| n.0), upto));
            // the word carried trailing punctuation (a comma, a full stop): the name ends here
            if upto != words[cursor].1 {
                break;
            }
            // only a single space may separate the words of one name
            if cursor + 1 < words.len() && words[cursor + 1].0 != words[cursor].1 + 1 {
                break;
            }
            cursor += 1;
        }
        if let Some(n) = name {
            out.push(n);
        }
        idx = cursor.max(idx + 1);
    }
    out
}

/// Sign-off lines after which the next line is the sender's name (lowercase, punctuation trimmed).
const SIGN_OFFS: &[&str] = &[
    "kind regards",
    "best regards",
    "warm regards",
    "many thanks",
    "thank you",
    "yours sincerely",
    "yours faithfully",
    "best wishes",
    "regards",
    "thanks",
    "cheers",
    "sincerely",
    "best",
    "ta",
];

/// Words that start a greeting line ("Hi Zoe,").
const GREETINGS: &[&str] = &["hi", "hello", "hey", "dear", "g'day", "gday"];

/// Field labels whose value is a person ("Assignee: Ivy", "Closed by Ivy", "From: Ana Souza <ana@...>"), lowercase.
const FIELD_CUES: &[&str] = &[
    "assignee",
    "assigned to",
    "owner",
    "reporter",
    "author",
    "requester",
    "requested by",
    "closed by",
    "opened by",
    "resolved by",
    "authorised by",
    "authorized by",
    "approved by",
    "reviewed by",
    "prepared by",
    "signed by",
    "submitted by",
    "contact",
    "bill to",
    "ship to",
    "attn",
    "attention",
    "on-call",
    "on call",
    "patient",
    "customer",
    "client",
    "name",
    "from",
    "to",
    "cc",
    "bcc",
];

/// Capitalised words that follow those cues but are not a name.
const NOT_A_NAME: &[&str] = &[
    "all",
    "team",
    "everyone",
    "everybody",
    "folks",
    "there",
    "sir",
    "madam",
    "again",
    "support",
    "sales",
    "accounts",
    "admin",
    "unassigned",
    "none",
    "service",
    "services",
    "department",
    "customer",
    "client",
    "pty",
    "ltd",
    "limited",
    "inc",
    "llc",
    "corp",
    "group",
    "office",
    "desk",
    "centre",
    "center",
    "manager",
    "director",
    "sender",
    "recipient",
    "me",
    "us",
    "you",
    "him",
    "her",
    "them",
    "someone",
    "anyone",
    "nobody",
    "staff",
    "billing",
    "finance",
    "hr",
];

/// One name word at `from`: a capital letter then letters, `-` or an apostrophe, with at least one lower-case
/// letter. Returns its end.
fn name_word_end(line: &str, from: usize) -> Option<usize> {
    let rest = line.get(from..)?;
    let mut chars = rest.char_indices();
    let (_, first) = chars.next()?;
    if !first.is_uppercase() {
        return None;
    }
    let mut end = from + first.len_utf8();
    let mut lower = false;
    for (i, c) in chars {
        if c.is_alphabetic() || c == '-' || c == '\'' || c == '\u{2019}' {
            lower |= c.is_lowercase();
            end = from + i + c.len_utf8();
        } else {
            break;
        }
    }
    let word = &line[from..end];
    let core = word.trim_end_matches(|c: char| !c.is_alphabetic());
    (lower
        && core.chars().count() >= 2
        && !NOT_A_NAME.contains(&bare_word(core).as_str())
        && !NAME_TITLES.contains(&bare_word(core).as_str()))
    .then_some(from + core.len())
}

/// One to three name words from `from`, separated by single spaces: `(start, end)` and the byte just after.
fn name_at(line: &str, from: usize) -> Option<(usize, usize)> {
    let mut end = name_word_end(line, from)?;
    for _ in 0..2 {
        let Some(next) = line
            .get(end..)
            .filter(|r| r.starts_with(' '))
            .map(|_| end + 1)
        else {
            break;
        };
        match name_word_end(line, next) {
            Some(e) => end = e,
            None => break,
        }
    }
    Some((from, end))
}

/// `body` without the ASCII keyword `kw` at its start (compared case-insensitively), or `None`.
fn strip_keyword<'a>(body: &'a str, kw: &str) -> Option<&'a str> {
    let head = body.as_bytes().get(..kw.len())?;
    head.eq_ignore_ascii_case(kw.as_bytes())
        .then(|| body.get(kw.len()..))
        .flatten()
}

/// Lower-case words that may follow a name after "Closed by Ivy" without making the name longer or doubtful.
const NAME_FOLLOWERS: &[&str] = &[
    "on",
    "at",
    "in",
    "for",
    "and",
    "today",
    "yesterday",
    "after",
    "before",
];

/// The name a field cue at the start of `seg` introduces ("Assignee: Ivy", "Closed by Ivy on Monday"), as a range
/// into `seg`.
fn field_cue_name(seg: &str) -> Option<(usize, usize)> {
    let rest = FIELD_CUES.iter().find_map(|c| {
        strip_keyword(seg, c).filter(|r| {
            r.starts_with(':') || ((c.ends_with(" by") || c.ends_with(" to")) && r.starts_with(' '))
        })
    })?;
    let colon = rest.starts_with(':');
    let mut from = seg.len() - rest.len() + usize::from(colon);
    while seg[from..].starts_with(' ') {
        from += 1;
    }
    let (a, b) = name_at(seg, from)?;
    let tail = &seg[b..];
    let after = tail.trim_start_matches(' ');
    let ends = after.trim().is_empty()
        || after.starts_with(|c: char| {
            matches!(c, ',' | '!' | '.' | ';' | ':' | '<' | '(' | '|' | '\t')
        });
    // a short lower-case word may follow a spelled-out cue ("Closed by Ivy on Monday")
    let follower = tail
        .strip_prefix(' ')
        .and_then(|t| t.split(|c: char| !c.is_alphabetic()).next())
        .is_some_and(|w| NAME_FOLLOWERS.contains(&w));
    (ends || (!colon && follower)).then_some((a, b))
}

/// Names that the surrounding layout gives away: the greeting `Hi Zoe,`, the line under a sign-off
/// (`Kind regards,` / `Rosa Bennett`) and a person-valued field (`Assignee: Ivy`, `Closed by Ivy.`,
/// `From: Ana Souza <ana@example.com>`). Each needs the name to be one to three capitalised words and nothing
/// else on its line (or only the punctuation, a bracket or a short lower-case continuation that the cue allows),
/// so a company line or a sentence does not qualify. Returns byte ranges into `text`.
#[must_use]
pub fn cue_name_spans(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut prev_signoff = false;
    let mut base = 0;
    for raw in text.split_inclusive('\n') {
        let line = raw.trim_end_matches(['\n', '\r']);
        let indent = line.len() - line.trim_start().len();
        let body = &line[indent..];
        let tail_ok = |end: usize| {
            let tail = body[end..].trim_start_matches(' ');
            tail.trim().is_empty()
                || tail.starts_with(|c: char| {
                    matches!(c, ',' | '!' | '.' | ';' | ':' | '<' | '(' | '|' | '\t')
                })
        };
        let mut hit: Option<(usize, usize)> = None;
        if prev_signoff {
            // the whole line is the name
            if let Some((a, b)) = name_at(body, 0) {
                if body[b..]
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .is_empty()
                {
                    hit = Some((a, b));
                }
            }
        } else if let Some(rest) = GREETINGS
            .iter()
            .find_map(|g| strip_keyword(body, g).filter(|r| r.starts_with(' ')))
        {
            let from = body.len() - rest.len() + 1;
            if let Some((a, b)) = name_at(body, from) {
                if tail_ok(b) {
                    hit = Some((a, b));
                }
            }
        } else {
            // a field cue opens the line or a sentence inside it ("Resolution: fixed. Closed by Ivy.")
            let starts = std::iter::once(0).chain(body.match_indices(". ").map(|(i, _)| i + 2));
            for seg_start in starts {
                if let Some((a, b)) = field_cue_name(&body[seg_start..]) {
                    hit = Some((seg_start + a, seg_start + b));
                    break;
                }
            }
        }
        if let Some((a, b)) = hit {
            out.push((base + indent + a, base + indent + b));
        }
        let clean = line
            .trim()
            .trim_end_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        prev_signoff = SIGN_OFFS.contains(&clean.as_str());
        base += raw.len();
    }
    out
}

/// `(start, end)` of the words of `s` (maximal runs that are not whitespace), as byte offsets.
fn word_ranges(s: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(b)) => {
                out.push((b, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(b) = start {
        out.push((b, s.len()));
    }
    out
}

fn bare_word(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Narrow a model span `[start, end)` of `text` to the part that is the entity: for `PERSON` the
/// leading honorific is cut ("Dr Emily Carter" gives "Emily Carter"); for `LOCATION` a span of
/// generic nouns is dropped, a trailing facility word is cut and a comma-joined pair of capitalised
/// names ("Inverness, Scotland") becomes two spans; for structured identifier classes
/// (`DRIVER_LICENCE`, `PASSPORT_NUMBER`, `BANK_ACCOUNT`) a span with no ASCII digit is dropped so a
/// bare field label ("TFN", "ACN") is never redacted as an identifier number. Returns the byte
/// ranges to report (usually one).
fn refine(entity_type: &str, text: &str, start: usize, end: usize) -> Vec<(usize, usize)> {
    let Some(span) = text.get(start..end) else {
        return Vec::new();
    };
    let words = word_ranges(span);
    match entity_type {
        "PERSON" => {
            let mut first = 0;
            while first + 1 < words.len()
                && HONORIFICS.contains(&bare_word(&span[words[first].0..words[first].1]).as_str())
            {
                first += 1;
            }
            if first + 1 == words.len()
                && HONORIFICS.contains(&bare_word(&span[words[first].0..words[first].1]).as_str())
            {
                return Vec::new(); // only a title
            }
            let from = words.get(first).map_or(0, |w| w.0);
            vec![(start + from, end)]
        }
        "LOCATION" => {
            let lowered: Vec<String> = words.iter().map(|&(a, b)| bare_word(&span[a..b])).collect();
            let generic = |w: &str| GENERIC_PLACE_WORDS.contains(&w) || FACILITY_WORDS.contains(&w);
            if lowered.iter().all(|w| generic(w.as_str())) {
                return Vec::new();
            }
            let capitalised =
                |&(a, _): &(usize, usize)| span[a..].chars().next().is_some_and(char::is_uppercase);
            let mut n = words.len();
            while n > 1
                && FACILITY_WORDS.contains(&lowered[n - 1].as_str())
                && words[..n - 1].iter().any(capitalised)
            {
                n -= 1;
            }
            let upto = words[n - 1].1;
            // "Inverness, Scotland": a word ending in a comma, with a capitalised word on each side
            let mut out = Vec::new();
            let mut from = 0;
            for i in 0..n.saturating_sub(1) {
                let (_, e) = words[i];
                if span[..e].ends_with(',') && capitalised(&words[i]) && capitalised(&words[i + 1])
                {
                    out.push((start + words[from].0, start + e - 1));
                    from = i + 1;
                }
            }
            out.push((start + words[from].0, start + upto));
            out
        }
        "DRIVER_LICENCE" | "PASSPORT_NUMBER" | "BANK_ACCOUNT" => {
            if !span.as_bytes().iter().any(u8::is_ascii_digit) {
                return Vec::new();
            }
            vec![(start, end)]
        }
        _ => vec![(start, end)],
    }
}

/// Turn one model span into [`Span`]s over the full text. `base` is the chunk's byte offset in
/// the full text, `(s, e)` the model's byte offsets into the chunk and `value` the text the model
/// says it matched. `gline-rs` builds spans from byte offsets of its own word splitter over the
/// unmodified input, so the slice must equal `value`; if it does not (or the bounds are not on
/// char boundaries) the span is dropped rather than guessed at. The span is then narrowed by
/// [`refine`] (titles, generic place nouns).
#[cfg_attr(not(feature = "ner"), allow(dead_code))] // only the `ner` backend calls it; the tests always do
fn model_span(
    text: &str,
    base: usize,
    (s, e): (usize, usize),
    value: &str,
    class: &str,
    score: f32,
) -> Vec<Span> {
    let (Some(start), Some(end)) = (base.checked_add(s), base.checked_add(e)) else {
        return Vec::new();
    };
    if start >= end || text.get(start..end) != Some(value) || value.trim().is_empty() {
        return Vec::new();
    }
    let mut entity_type = normalize_entity(class);
    if entity_type == "ADDRESS" && is_bare_street(value) {
        // a named road on its own is a place, not an address (an address has a house number)
        "LOCATION".clone_into(&mut entity_type);
    }
    refine(&entity_type, text, start, end)
        .into_iter()
        .filter(|&(a, b)| a < b)
        .map(|(a, b)| Span::owned(entity_type.clone(), a, b, score))
        .collect()
}

// ── with the `ner` feature: the real gline-rs-backed engine ─────────────────────────────────

#[cfg(feature = "ner")]
mod backend {
    use super::NerConfig;
    use crate::merge::Span;
    use anyhow::{Context, Result};

    // gline-rs is exported as the `gliner` crate.
    use gliner::model::output::decoded::SpanOutput;
    use gliner::model::pipeline::span::SpanMode;
    use gliner::model::pipeline::token::TokenMode;
    use gliner::model::{input::text::TextInput, params::Parameters, GLiNER};
    use orp::params::RuntimeParameters;

    /// `GLiNER` checkpoints come in two architectures with different ONNX inputs: span mode
    /// (`span_idx` / `span_mask`; the default `knowledgator/gliner-pii-base-v1.0` is one) and
    /// token mode. Driving a model with the wrong pipeline fails on *every* inference with
    /// "input tensors mismatch", which the fail-soft engine would turn into a silent
    /// regex-only service, so the mode is established once at load time.
    enum Model {
        Span(GLiNER<SpanMode>),
        Token(GLiNER<TokenMode>),
    }

    impl Model {
        fn inference(&self, input: TextInput) -> gliner::util::result::Result<SpanOutput> {
            match self {
                Model::Span(m) => m.inference(input),
                Model::Token(m) => m.inference(input),
            }
        }
    }

    /// The Hugging Face Hub client, configured from the environment: `HF_HOME` (cache dir, models
    /// under `$HF_HOME/hub`) and `HF_ENDPOINT`. `Api::new()` reads neither and always uses
    /// `~/.cache/huggingface`, so a deployment that mounted a model volume at `HF_HOME` (the
    /// Dockerfile, compose file and Helm chart all do) never used it and re-downloaded the model.
    pub(super) fn hf_api() -> Result<hf_hub::api::sync::Api> {
        hf_hub::api::sync::ApiBuilder::from_env()
            .build()
            .context("init hf-hub API")
    }

    /// A loaded `GLiNER` model + the configured label set. Holds an ONNX session; build once at
    /// startup and share (`Arc`) — `inference` is the cheap part, `new` is not.
    pub struct NerEngine {
        model: Model,
        labels: Vec<String>,
        score: f32,
    }

    impl NerEngine {
        /// Resolve `tokenizer.json` + `model.onnx` for `cfg.model_id` from the Hugging Face Hub
        /// (cache dir from `HF_HOME`, endpoint from `HF_ENDPOINT`), then build the `GLiNER`
        /// model. Returns an error if download or model construction fails — the caller
        /// ([`crate::Engine::from_env`]) logs it and degrades to regex-only.
        pub fn load(cfg: &NerConfig) -> Result<Self> {
            let api = hf_api()?;
            let repo = api.model(cfg.model_id.clone());
            let tokenizer = repo
                .get("tokenizer.json")
                .with_context(|| format!("fetch tokenizer.json for {}", cfg.model_id))?;
            // GLiNER ONNX weights are conventionally at onnx/model.onnx, sometimes model.onnx.
            let model_path = repo
                .get("onnx/model.onnx")
                .or_else(|_| repo.get("model.onnx"))
                .with_context(|| format!("fetch ONNX weights for {}", cfg.model_id))?;
            let tokenizer = tokenizer.to_str().context("tokenizer path not UTF-8")?;
            let model_path = model_path.to_str().context("model path not UTF-8")?;
            // `PII_NER_THREADS` sets the ONNX Runtime thread count (gline-rs defaults to 4).
            let threads = std::env::var("PII_NER_THREADS")
                .ok()
                .and_then(|t| t.trim().parse::<usize>().ok())
                .filter(|&t| t > 0);
            let params = || Parameters::default().with_threshold(cfg.threshold);
            let runtime = || {
                let rt = RuntimeParameters::default();
                match threads {
                    Some(t) => rt.with_threads(t),
                    None => rt,
                }
            };
            // gline-rs returns `Box<dyn Error + Send + Sync>`, which doesn't impl `Error` — so
            // `anyhow::Context` doesn't apply; map it to an `anyhow::Error` carrying the message.
            let span = GLiNER::<SpanMode>::new(params(), runtime(), tokenizer, model_path)
                .map_err(|e| anyhow::anyhow!("construct GLiNER model: {e}"))?;
            // One probe inference decides the mode: a span-mode pipeline cannot feed a token-mode
            // model (and vice versa), and the mismatch only surfaces when inference runs.
            let probe = TextInput::from_str(&["probe"], &["person name"])
                .map_err(|e| anyhow::anyhow!("build GLiNER probe input: {e}"))?;
            let model = match span.inference(probe) {
                Ok(_) => Model::Span(span),
                Err(span_err) => {
                    drop(span);
                    let token =
                        GLiNER::<TokenMode>::new(params(), runtime(), tokenizer, model_path)
                            .map_err(|e| anyhow::anyhow!("construct GLiNER model: {e}"))?;
                    let probe = TextInput::from_str(&["probe"], &["person name"])
                        .map_err(|e| anyhow::anyhow!("build GLiNER probe input: {e}"))?;
                    token.inference(probe).map_err(|token_err| {
                        anyhow::anyhow!(
                            "{} runs in neither GLiNER mode (span: {span_err}; token: {token_err})",
                            cfg.model_id
                        )
                    })?;
                    Model::Token(token)
                }
            };
            Ok(Self {
                model,
                labels: cfg.labels.clone(),
                score: cfg.score,
            })
        }

        /// Run inference over `text` and return one [`Span`] per entity the model found, at the
        /// model's own byte offsets (typed by [`normalize_entity`]). Only what the model tagged is
        /// reported: a name is not searched for elsewhere in the text, so "Ali" in "Alice" or a
        /// name inside an address is not tagged unless the model tagged it there. Texts longer than
        /// [`CHUNK_TOKENS`] word tokens are scored in chunks.
        pub fn scan(&self, text: &str) -> Result<Vec<Span>> {
            if text.is_empty() || self.labels.is_empty() {
                return Ok(Vec::new());
            }
            let label_refs: Vec<&str> = self.labels.iter().map(String::as_str).collect();
            let ranges = super::chunk_ranges(text, super::CHUNK_TOKENS);
            let chunks: Vec<&str> = ranges.iter().map(|&(a, b)| &text[a..b]).collect();
            // gline-rs's `Result` is over `Box<dyn Error + Send + Sync>` (no `Error` impl) — map to anyhow.
            let input = TextInput::from_str(&chunks, &label_refs)
                .map_err(|e| anyhow::anyhow!("build GLiNER input: {e}"))?;
            let output = self
                .model
                .inference(input)
                .map_err(|e| anyhow::anyhow!("GLiNER inference: {e}"))?;
            let mut out = Vec::new();
            for (spans, &(base, _)) in output.spans.iter().zip(&ranges) {
                for span in spans {
                    let hit = super::model_span(
                        text,
                        base,
                        span.offsets(),
                        span.text(),
                        span.class(),
                        self.score,
                    );
                    if hit.is_empty() {
                        tracing::debug!(
                            class = span.class(),
                            "NER span dropped: offsets do not match the input text, or only a title / generic noun"
                        );
                    }
                    out.extend(hit);
                }
            }
            // a lone surname after a title that the model missed, and names the layout gives away
            for (a, b) in super::title_name_spans(text)
                .into_iter()
                .chain(super::cue_name_spans(text))
            {
                if !out.iter().any(|m| m.start < b && a < m.end) {
                    out.push(Span::owned("PERSON".to_owned(), a, b, self.score));
                }
            }
            Ok(out)
        }
    }
}

#[cfg(feature = "ner")]
pub use backend::NerEngine;

// ── without the `ner` feature: a stub so the rest of the crate compiles unchanged ───────────

#[cfg(not(feature = "ner"))]
use anyhow::Result;

/// Stub engine for `--no-default-features` builds (no `gline-rs`, no ONNX). [`NerEngine::load`]
/// always errors; [`crate::Engine`] then runs regex/checksum only.
#[cfg(not(feature = "ner"))]
pub struct NerEngine {
    _private: (),
}

#[cfg(not(feature = "ner"))]
impl NerEngine {
    /// Always `Err` — this build was compiled without the `ner` feature.
    pub fn load(_cfg: &NerConfig) -> Result<Self> {
        anyhow::bail!("pii-core built without the `ner` feature — contextual NER pass unavailable")
    }

    /// Never called (load always fails) — returns empty.
    pub fn scan(&self, _text: &str) -> Result<Vec<Span>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_normalisation() {
        assert_eq!(normalize_entity("person name"), "PERSON");
        assert_eq!(normalize_entity("Organisation"), "ORGANIZATION");
        assert_eq!(normalize_entity("location"), "LOCATION");
        assert_eq!(normalize_entity("street address"), "ADDRESS");
        assert_eq!(normalize_entity("date of birth"), "DATE_OF_BIRTH");
        assert_eq!(normalize_entity("medicare card"), "MEDICARE_CARD");
    }

    #[test]
    fn short_text_is_one_chunk() {
        assert_eq!(chunk_ranges("Mia Chen lives in Perth.", 300), [(0, 24)]);
        assert_eq!(chunk_ranges("", 300), [(0, 0)]);
    }

    #[test]
    fn long_text_is_cut_into_covering_chunks() {
        let line = "Mia Chen lives in Perth, call 0412 345 678.\n"; // 12 tokens a line
        let text = line.repeat(100);
        let ranges = chunk_ranges(&text, 50);
        assert!(ranges.len() > 1);
        // contiguous, covering, each within the token budget, cut on line breaks here
        assert_eq!(ranges[0].0, 0);
        assert_eq!(ranges.last().map(|r| r.1), Some(text.len()));
        for w in ranges.windows(2) {
            assert_eq!(w[0].1, w[1].0);
        }
        for &(a, b) in &ranges {
            assert!(token_ends(&text[a..b]).len() <= 50, "{a}..{b}");
            assert!(text.is_char_boundary(a) && text.is_char_boundary(b));
            assert!(b == text.len() || text[..b].ends_with('\n'));
        }
    }

    #[test]
    fn chunking_without_line_breaks_cuts_between_tokens() {
        let text = "naïve café résumé ".repeat(200);
        for &(a, b) in &chunk_ranges(&text, 40) {
            assert!(text.is_char_boundary(a) && text.is_char_boundary(b));
            assert!(token_ends(&text[a..b]).len() <= 40);
        }
    }

    #[test]
    fn token_split_matches_the_model_splitter() {
        // `\w+(?:[-_]\w+)*|\S`: "oh-yeah" is one token, "a." is two, "x-" is two
        assert_eq!(token_ends("This is an oh-yeah test").len(), 5);
        assert_eq!(token_ends("a. x- b_c").len(), 5);
    }

    #[test]
    fn model_span_uses_model_offsets_and_checks_them() {
        let text = "Alice and Ali met Ali"; // "Ali" at 10..13 and at 18..21, and inside "Alice" at 0..3
        let at = |base, off, value| {
            model_span(text, base, off, value, "person name", 0.6)
                .first()
                .map(|s| (s.start, s.end))
        };
        // only the one the model tagged, not every "Ali" in the text
        assert_eq!(at(0, (10, 13), "Ali"), Some((10, 13)));
        // chunk-relative offsets are shifted by the chunk base (chunk "met Ali" starts at 14)
        assert_eq!(at(14, (4, 7), "Ali"), Some((18, 21)));
        // offsets that do not point at the claimed text are dropped, never guessed at
        assert_eq!(at(0, (4, 7), "Ali"), None);
        assert_eq!(at(0, (0, 99), "Alice"), None);
        assert_eq!(at(0, (3, 3), ""), None);
        assert_eq!(at(0, (5, 4), "x"), None);
        // the type comes from the label
        let s = model_span(text, 0, (10, 13), "Ali", "location", 0.6);
        assert_eq!(
            s.first().map(|s| s.entity_type.clone().into_owned()),
            Some("LOCATION".to_owned())
        );
        // multi-byte text: offsets are bytes, and a cut inside a character is refused
        let t = "Zoë Chen";
        let at_t = |off, value| {
            model_span(t, 0, off, value, "person name", 0.6)
                .first()
                .map(|s| (s.start, s.end))
        };
        assert_eq!(at_t((0, 4), "Zoë"), Some((0, 4)));
        assert_eq!(at_t((0, 3), "Zo"), None);
    }

    /// `refine` over a whole sentence: the model's `(start, end)` for `needle`, the text kept.
    #[allow(clippy::expect_used)] // a test helper: a missing needle should abort loudly
    fn refined(entity: &str, text: &str, needle: &str) -> Vec<String> {
        let start = text.find(needle).expect("needle in text");
        refine(entity, text, start, start + needle.len())
            .into_iter()
            .map(|(a, b)| text[a..b].to_owned())
            .collect()
    }

    #[test]
    fn a_title_is_not_part_of_the_name() {
        for (text, span, want) in [
            (
                "Dr Emily Carter will see you",
                "Dr Emily Carter",
                "Emily Carter",
            ),
            (
                "Mrs Dorothy Ainsley called",
                "Mrs Dorothy Ainsley",
                "Dorothy Ainsley",
            ),
            ("Dear Ms. Okonkwo,", "Ms. Okonkwo", "Okonkwo"),
            ("thanks MR SMITH", "MR SMITH", "SMITH"),
            (
                "Dame Judith Hartnell spoke",
                "Dame Judith Hartnell",
                "Judith Hartnell",
            ),
            ("Nurse Patel arrived", "Nurse Patel", "Patel"),
            (
                "Aunty Maisie Turner",
                "Aunty Maisie Turner",
                "Maisie Turner",
            ),
            ("Prof Dr Anna Weiss", "Prof Dr Anna Weiss", "Anna Weiss"),
            // no title: untouched, including a name that merely starts like one
            ("Sarah Mitchell moved", "Sarah Mitchell", "Sarah Mitchell"),
            ("Drake Mitchell moved", "Drake Mitchell", "Drake Mitchell"),
            ("Missy Elliott sang", "Missy Elliott", "Missy Elliott"),
        ] {
            assert_eq!(refined("PERSON", text, span), [want], "{span:?}");
        }
        // a lone title is not a name
        assert!(refined("PERSON", "ask the Judge", "Judge").is_empty());
        assert!(refined("PERSON", "Dr. said", "Dr.").is_empty());
        // only PERSON is narrowed
        assert_eq!(
            refined("ORGANIZATION", "Dr Foo Pty", "Dr Foo Pty"),
            ["Dr Foo Pty"]
        );
    }

    #[test]
    fn generic_nouns_are_not_places() {
        for (text, span) in [
            ("at the front desk today", "front desk"),
            ("she is at home", "home"),
            ("the office was closed", "office"),
            ("by the river", "river"),
            ("this country", "country"),
        ] {
            assert!(refined("LOCATION", text, span).is_empty(), "{span:?}");
        }
        // named places, including ones that contain such a word, stay
        for (text, span) in [
            ("flew to Perth today", "Perth"),
            ("the Murray River flooded", "Murray River"),
            ("Home Hill is in Queensland", "Home Hill"),
            ("Lake Eyre is dry", "Lake Eyre"),
            ("in New South Wales", "New South Wales"),
        ] {
            assert_eq!(refined("LOCATION", text, span), [span], "{span:?}");
        }
    }

    #[test]
    fn a_facility_word_after_a_place_is_cut() {
        assert_eq!(
            refined("LOCATION", "at the Dandenong depot", "Dandenong depot"),
            ["Dandenong"]
        );
        assert_eq!(
            refined("LOCATION", "the Gold Coast store", "Gold Coast store"),
            ["Gold Coast"]
        );
        // nothing is left of a span that is only a facility word
        assert!(refined("LOCATION", "at the depot", "depot").is_empty());
        // a facility word with no capitalised name before it is kept out by the generic rule or stays
        assert_eq!(refined("LOCATION", "Ipswich", "Ipswich"), ["Ipswich"]);
    }

    #[test]
    fn two_places_joined_by_a_comma_are_two_spans() {
        assert_eq!(
            refined(
                "LOCATION",
                "from Inverness, Scotland today",
                "Inverness, Scotland"
            ),
            ["Inverness", "Scotland"]
        );
        assert_eq!(
            refined(
                "LOCATION",
                "in Perth, Western Australia.",
                "Perth, Western Australia"
            ),
            ["Perth", "Western Australia"]
        );
        // a lowercase word after the comma is not another place
        assert_eq!(
            refined("LOCATION", "Paris, france", "Paris, france"),
            ["Paris, france"]
        );
        // no comma: one span
        assert_eq!(
            refined("LOCATION", "Alice Springs", "Alice Springs"),
            ["Alice Springs"]
        );
    }

    #[test]
    fn model_span_applies_the_refinement_with_offsets_into_the_full_text() {
        let text = "Ask Dr Emily Carter in Inverness, Scotland about it";
        let p = model_span(text, 0, (4, 19), "Dr Emily Carter", "person name", 0.6);
        assert_eq!(p.len(), 1);
        assert_eq!(&text[p[0].start..p[0].end], "Emily Carter");
        let l = model_span(text, 0, (23, 42), "Inverness, Scotland", "location", 0.6);
        let got: Vec<&str> = l.iter().map(|s| &text[s.start..s.end]).collect();
        assert_eq!(got, ["Inverness", "Scotland"]);
        // a chunk that does not start the text: offsets are shifted by the base
        let text = "Intro line.\nDr Emily Carter called.";
        let p = model_span(text, 12, (0, 15), "Dr Emily Carter", "person", 0.6);
        assert_eq!(p.len(), 1);
        assert_eq!(&text[p[0].start..p[0].end], "Emily Carter");
    }

    #[test]
    fn a_road_on_its_own_is_a_place_and_an_address_stays_one() {
        let text = "The hotel is on Victoria Road near the river.";
        let l = model_span(text, 0, (16, 29), "Victoria Road", "street address", 0.6);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].entity_type, "LOCATION");
        let text = "Post it to 12 Victoria Road, Hobart.";
        let a = model_span(text, 0, (11, 27), "12 Victoria Road", "street address", 0.6);
        assert_eq!(a[0].entity_type, "ADDRESS");
        // no street word, or a lower-case one: not a named road
        assert!(!is_bare_street("the road"));
        assert!(!is_bare_street("Victoria"));
        assert!(!is_bare_street("Flat 4 Smith Street"));
        assert!(is_bare_street("Pacific Highway"));
    }

    #[test]
    fn digitless_identifier_spans_are_dropped() {
        for (entity, text, span) in [
            ("DRIVER_LICENCE", "TFN 123456782", "TFN"),
            (
                "DRIVER_LICENCE",
                "bring your driver licence",
                "driver licence",
            ),
            ("PASSPORT_NUMBER", "show passport at gate", "passport"),
            ("BANK_ACCOUNT", "Supplier ACN: 004 085 616", "ACN"),
        ] {
            assert_eq!(
                refined(entity, text, span),
                Vec::<String>::new(),
                "{entity}:{span:?}"
            );
        }
        for (entity, text, span) in [
            ("DRIVER_LICENCE", "licence AB123456 on file", "AB123456"),
            (
                "PASSPORT_NUMBER",
                "passport PA1234567 verified",
                "PA1234567",
            ),
            ("BANK_ACCOUNT", "acct 012-345 67890", "012-345 67890"),
        ] {
            assert_eq!(refined(entity, text, span), [span], "{entity}:{span:?}");
        }
    }

    fn titled(text: &str) -> Vec<&str> {
        title_name_spans(text)
            .into_iter()
            .map(|(a, b)| &text[a..b])
            .collect()
    }

    #[test]
    fn a_title_introduces_a_name() {
        assert_eq!(
            titled("Dear Mr Hargreaves, your application was successful."),
            ["Hargreaves"]
        );
        assert_eq!(titled("Mrs Dorothy Ainsley has asked"), ["Dorothy Ainsley"]);
        assert_eq!(titled("Dr. Emily Carter will see you"), ["Emily Carter"]);
        assert_eq!(titled("Prof Dr Anna Weiss spoke"), ["Anna Weiss"]);
        assert_eq!(titled("Dr Taylor and Mr Singh met"), ["Taylor", "Singh"]);
        assert_eq!(titled("Thank you, Ms O'Brien."), ["O'Brien"]);
        assert_eq!(titled("Mr Jean-Luc Picard of Paris"), ["Jean-Luc Picard"]);
        // at most three words
        assert_eq!(
            titled("Dr Anna Maria Louise Smith arrived"),
            ["Anna Maria Louise"]
        );
        // a lower-case word after the title, a title at the end, a lone initial: nothing
        assert!(titled("the doctor said Dr is short for doctor").is_empty());
        assert!(titled("Please ask the Judge").is_empty());
        assert!(titled("Mr x arrived").is_empty());
        assert!(titled("dr smith").is_empty());
        // double space ends the name
        assert_eq!(titled("Mr Ben  Jones"), ["Ben"]);
        // a name that merely starts with a title's letters is not introduced by one
        assert!(titled("Drake Mitchell moved").is_empty());
    }

    fn cued(text: &str) -> Vec<&str> {
        cue_name_spans(text)
            .into_iter()
            .map(|(a, b)| &text[a..b])
            .collect()
    }

    #[test]
    fn a_greeting_a_sign_off_or_a_field_gives_the_name_away() {
        assert_eq!(cued("Hi Zo\u{eb},\n\nSee below."), ["Zo\u{eb}"]);
        assert_eq!(cued("Dear Ben Harper,\nThanks"), ["Ben Harper"]);
        assert_eq!(cued("Hello Ivy!"), ["Ivy"]);
        assert_eq!(
            cued("Thanks for that.\n\nKind regards,\nRosa Bennett\nGreyfell Surveying\n(08) 5550 0000"),
            ["Rosa Bennett"]
        );
        assert_eq!(cued("Cheers,\nJos\u{e9} Wang"), ["Jos\u{e9} Wang"]);
        assert_eq!(cued("Best,\r\nTessa\r\njack@example.org"), ["Tessa"]);
        assert_eq!(
            cued("Assignee: Tessa Abdullah\nStatus: open"),
            ["Tessa Abdullah"]
        );
        assert_eq!(cued("Resolution: fixed. Closed by Ivy."), ["Ivy"]);
        assert_eq!(cued("Closed by Ivy.\n"), ["Ivy"]);
        assert_eq!(cued("Authorised by Zoe Fraser"), ["Zoe Fraser"]);
        assert_eq!(
            cued("From: Callum Fernandez <c@example.com>"),
            ["Callum Fernandez"]
        );
        assert_eq!(cued("To: Jose Wang, Darwin"), ["Jose Wang"]);
        assert_eq!(cued("  Bill to: Thomas Petrov\nx"), ["Thomas Petrov"]);
        assert_eq!(cued("Closed by Ivy on Monday"), ["Ivy"]);
        assert_eq!(cued("# on-call: Zoe, +61491579713"), Vec::<&str>::new());
    }

    #[test]
    fn layout_cues_leave_companies_sentences_and_labels_alone() {
        // not a name: company words, all capitals, a sentence, a lower-case word, digits, a bare cue word
        for text in [
            "Thanks,\nAcme Pty Ltd",
            "Regards,\nHR Department",
            "Regards,\nSupport Team",
            "Best,\nthe team at Acme",
            "Thanks,\nSee you on Monday",
            "Cheers,\n\nIvy",
            "Hi there,\n",
            "Hi All,",
            "Hello everyone!",
            "Hi Ivy and Ben, how are you",
            "From Sydney to Perth in a day",
            "To Sydney, with love",
            "From: unassigned",
            "Assignee: none",
            "Closed by the system.",
            "Closed by 12 Smith Street",
            "Contact: 0491 570 000",
            "Name: Pty Ltd",
            "Dear Mr Hargreaves,",
            "Best wishes for the new year",
            "Assigned to Sydney office",
        ] {
            assert!(cued(text).is_empty(), "{text:?} -> {:?}", cued(text));
        }
        // a Kelvin sign lower-cases to an ASCII letter: no panic, no hit
        let _ = cued("\u{212a}\u{212a} Ivy,\n\u{212a}");
    }

    /// `HF_HOME` must decide where the model is looked for (the deployment manifests rely on it).
    /// A fake cached snapshot is found with the Hub endpoint pointing at a closed port, so a pass
    /// proves the cache under `HF_HOME` was used and nothing was downloaded.
    #[cfg(feature = "ner")]
    #[test]
    #[allow(clippy::expect_used)] // a test: a failed setup step should abort it loudly
    fn hf_home_decides_where_the_model_is_looked_for() {
        let dir = std::env::temp_dir().join(format!("pii-core-hf-home-{}", std::process::id()));
        let repo = dir.join("hub").join("models--acme--tiny-ner");
        std::fs::create_dir_all(repo.join("refs")).expect("create refs dir");
        std::fs::create_dir_all(repo.join("snapshots").join("abc123"))
            .expect("create snapshot dir");
        std::fs::write(repo.join("refs").join("main"), "abc123").expect("write ref");
        std::fs::write(
            repo.join("snapshots").join("abc123").join("tokenizer.json"),
            "{}",
        )
        .expect("write file");
        std::env::set_var("HF_HOME", &dir);
        std::env::set_var("HF_ENDPOINT", "http://127.0.0.1:9");
        let got = backend::hf_api()
            .expect("client")
            .model("acme/tiny-ner".to_owned())
            .get("tokenizer.json");
        std::env::remove_var("HF_HOME");
        std::env::remove_var("HF_ENDPOINT");
        let got = got.expect("found in the cache under HF_HOME, without the network");
        assert!(got.starts_with(&dir), "{got:?} is not under {dir:?}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn config_from_env_defaults() {
        let c = NerConfig::default();
        assert_eq!(c.model_id, DEFAULT_MODEL_ID);
        assert!(!c.labels.is_empty());
        assert!((c.score - 0.6).abs() < f32::EPSILON);
        assert!((c.threshold - DEFAULT_THRESHOLD).abs() < f32::EPSILON);
        assert!(c.labels.iter().any(|l| l == "location"));
    }

    /// `PII_NER_THRESHOLD` is read only when it is a probability strictly between 0 and 1.
    /// (One test, so the process-wide environment is touched from one thread at a time.)
    #[test]
    fn threshold_env_is_validated() {
        let get = |v: &str| {
            std::env::set_var("PII_NER_THRESHOLD", v);
            let t = NerConfig::from_env().threshold;
            std::env::remove_var("PII_NER_THRESHOLD");
            t
        };
        assert!((get("0.3") - 0.3).abs() < 1e-6);
        assert!((get(" 0.75 ") - 0.75).abs() < 1e-6);
        for bad in ["0", "1", "-0.2", "1.5", "abc", ""] {
            assert!(
                (get(bad) - DEFAULT_THRESHOLD).abs() < f32::EPSILON,
                "{bad:?}"
            );
        }
    }
}
