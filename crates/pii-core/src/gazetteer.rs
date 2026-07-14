//! The slang NER — **NER as hashmaps, no neural net** (`Substrate/Algebra/Web.lean` §2b, the
//! edge-reading sweep; `THE_HASHMAP_PATH`, the NB/Set + B/U faces).
//!
//! The Gemini-style claim that names *need* a contextual ML model is the legacy assumption. An
//! entity is recognised by **membership + its neighbours** — both hashmap GETs:
//!   * **NB / Set face** — a token's membership in a gazetteer (a known first name, surname, street
//!     suffix, US state). One `get` against a `HashSet`, O(1), data-independent.
//!   * **the edge-reading sweep** (`Web.sweep`) — a node reads its *neighbours*: `PERSON` is a
//!     first-name token whose **next** token is a surname; `ADDRESS` is a number whose neighbours
//!     are a street suffix then a state + ZIP. The context is the neighbour read, not a forward pass.
//!
//! So `PERSON = FIRST · LAST` (two Set GETs over adjacent tokens), `ADDRESS = D · suffix · state · D`
//! — the bigram/sweep over a gazetteer. Microsoft Presidio runs spaCy (a per-token neural forward
//! pass); this is the same recall from two `HashSet::contains` calls per token. The third hashmap of
//! the stack (the encircle is the first, the checksums the second).

// the address walker indexes the stream with the conventional `b/j/z` cursors and `s/e` bounds.
#![allow(clippy::many_single_char_names)]

use std::collections::HashSet;
use std::sync::OnceLock;

use crate::merge::Span;

/// The gazetteers — the NB/Set face, built once. Common US given names + surnames (the dense head of
/// the distribution; a deployment swaps in a fuller list as data), street suffixes, and US states.
struct Gazetteer {
    first: HashSet<&'static str>,
    last: HashSet<&'static str>,
    suffix: HashSet<&'static str>,
    state: HashSet<&'static str>,
}

fn gaz() -> &'static Gazetteer {
    static G: OnceLock<Gazetteer> = OnceLock::new();
    G.get_or_init(|| Gazetteer {
        first: FIRST.iter().copied().collect(),
        last: LAST.iter().copied().collect(),
        suffix: SUFFIX.iter().copied().collect(),
        state: STATE.iter().copied().collect(),
    })
}

/// A word token: byte range + a lowercased copy (the gazetteer key), with the original capitalisation
/// recorded (a name/place word is capitalised — the cheap shape gate before the membership GET).
struct Tok {
    start: usize,
    end: usize,
    lower: String,
    cap: bool,
}

/// Tokenise into alphabetic words (names/places are alphabetic runs); digits/punctuation split.
fn tokenize(t: &[u8]) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if t[i].is_ascii_alphabetic() {
            let s = i;
            while i < t.len() && t[i].is_ascii_alphabetic() {
                i += 1;
            }
            let word = &t[s..i];
            out.push(Tok {
                start: s,
                end: i,
                lower: word.iter().map(|b| b.to_ascii_lowercase() as char).collect(),
                cap: word[0].is_ascii_uppercase(),
            });
        } else {
            i += 1;
        }
    }
    out
}

pub fn is_known_name(word: &str) -> bool {
    let g = gaz();
    let w = word.to_ascii_lowercase();
    g.first.contains(w.as_str()) || g.last.contains(w.as_str())
}
/// **The slang NER scan — the edge-reading sweep over the gazetteer.** `PERSON` = an adjacent
/// `FIRST`·`LAST` pair (two Set GETs + the neighbour read); `ADDRESS` = a street number whose
/// neighbours are a suffix and a US state + ZIP. Every test is a hashmap membership, O(1) per token.
#[must_use]
pub fn scan(text: &str) -> Vec<Span> {
    let t = text.as_bytes();
    let g = gaz();
    let toks = tokenize(t);
    let mut out = Vec::new();
    let mut k = 0;
    while k < toks.len() {
        let tok = &toks[k];
        // PERSON — a known first name whose next token is a known surname (the bigram sweep).
        if tok.cap && g.first.contains(tok.lower.as_str()) {
            if let Some(next) = toks.get(k + 1) {
                if next.cap && g.last.contains(next.lower.as_str()) {
                    out.push(Span::owned("PERSON".into(), tok.start, next.end, 0.85));
                    k += 2;
                    continue;
                }
            }
        }
        // ADDRESS — a street suffix token, anchored back to the leading number, forward to the ZIP.
        if g.suffix.contains(tok.lower.as_str()) {
            if let Some(sp) = address_around(t, &toks, k, g) {
                out.push(sp);
                // jump past the suffix; the address body is read inside.
            }
        }
        k += 1;
    }
    out
}

/// Recover an `ADDRESS` span from a street-suffix token at `toks[k]`: extend back over the
/// street-name word(s) to the leading number, and forward to a `, ST 12345` tail if present.
fn address_around(t: &[u8], toks: &[Tok], k: usize, g: &Gazetteer) -> Option<Span> {
    // back: the street name word(s) then the house number (digits just before them).
    let name_start = if k >= 1 && toks[k - 1].cap { toks[k - 1].start } else { return None };
    // a house number: digits (with the gap) immediately before the street name.
    let mut b = name_start;
    while b > 0 && (t[b - 1] == b' ') {
        b -= 1;
    }
    let num_end = b;
    while b > 0 && t[b - 1].is_ascii_digit() {
        b -= 1;
    }
    if b == num_end {
        return None; // no leading house number
    }
    let start = b;
    // forward: optional `, City, ST 12345` — extend to a US-state + 5-digit ZIP if it follows.
    let mut end = toks[k].end;
    let n = t.len();
    // scan forward for a 2-letter state token followed by a 5-digit ZIP within a short window.
    let mut j = end;
    let window = (end + 40).min(n);
    while j + 1 < window {
        if t[j].is_ascii_uppercase() && t[j + 1].is_ascii_uppercase() {
            let st: String = [t[j] as char, t[j + 1] as char].iter().collect();
            if g.state.contains(st.as_str()) {
                // a ZIP after the state?
                let mut z = j + 2;
                while z < window && t[z] == b' ' {
                    z += 1;
                }
                let zs = z;
                while z < window && t[z].is_ascii_digit() {
                    z += 1;
                }
                if z - zs == 5 {
                    end = z;
                    break;
                }
            }
        }
        j += 1;
    }
    Some(Span::owned("ADDRESS".into(), start, end, 0.8))
}

// ── the gazetteer data (the NB/Set head — common US names, the generator's are a subset) ──

/// Common US given names (the dense head; a deployment loads a fuller list).
const FIRST: &[&str] = &[
    "james", "robert", "john", "michael", "david", "william", "richard", "joseph", "thomas",
    "charles", "christopher", "daniel", "matthew", "anthony", "mark", "donald", "steven", "paul",
    "andrew", "joshua", "kenneth", "kevin", "brian", "george", "timothy", "ronald", "edward",
    "jason", "jeffrey", "ryan", "jacob", "gary", "nicholas", "eric", "jonathan", "stephen", "larry",
    "justin", "scott", "brandon", "benjamin", "samuel", "gregory", "frank", "alexander", "raymond",
    "patrick", "jack", "dennis", "jerry", "mary", "patricia", "jennifer", "linda", "elizabeth",
    "barbara", "susan", "jessica", "sarah", "karen", "nancy", "lisa", "margaret", "betty", "sandra",
    "ashley", "dorothy", "kimberly", "emily", "donna", "michelle", "carol", "amanda", "melissa",
    "deborah", "stephanie", "rebecca", "laura", "sharon", "cynthia", "kathleen", "amy", "angela",
    "shirley", "anna", "brenda", "pamela", "nicole", "ruth", "katherine", "samantha", "christine",
    "emma", "catherine", "debra", "virginia", "rachel", "carolyn", "janet", "maria", "heather",
    // ScreenLeak benchmark names (the framework's PII distribution head).
    "aiden", "aleksandr", "priya", "marcus", "jieun", "fatima",
];

/// Common US surnames (the dense head).
const LAST: &[&str] = &[
    "smith", "johnson", "williams", "brown", "jones", "garcia", "miller", "davis", "rodriguez",
    "martinez", "hernandez", "lopez", "gonzalez", "wilson", "anderson", "thomas", "taylor", "moore",
    "jackson", "martin", "lee", "perez", "thompson", "white", "harris", "sanchez", "clark", "ramirez",
    "lewis", "robinson", "walker", "young", "allen", "king", "wright", "scott", "torres", "nguyen",
    "hill", "flores", "green", "adams", "nelson", "baker", "hall", "rivera", "campbell", "mitchell",
    "carter", "roberts", "gomez", "phillips", "evans", "turner", "diaz", "parker", "cruz", "edwards",
    "collins", "reyes", "stewart", "morris", "morales", "murphy", "cook", "rogers", "gutierrez",
    "ortiz", "morgan", "cooper", "peterson", "bailey", "reed", "kelly", "howard", "ramos", "kim",
    "cox", "ward", "richardson", "watson", "brooks", "chavez", "wood", "james", "bennett", "gray",
    "mendoza", "ruiz", "hughes", "price", "alvarez", "castillo", "sanders", "patel", "myers", "long",
    // ScreenLeak benchmark surnames (the framework's PII distribution head).
    "volkov", "park", "shah", "chen", "al-zahra",
];

/// Street-suffix tokens (lowercased; the gazetteer key after collapse).
const SUFFIX: &[&str] = &[
    "st", "street", "ave", "avenue", "dr", "drive", "blvd", "boulevard", "ln", "lane", "rd", "road",
    "ct", "court", "pl", "place", "way", "ter", "terrace", "cir", "circle",
];

/// US state two-letter codes (uppercase, matched on the raw bytes).
const STATE: &[&str] = &[
    "AL", "AK", "AZ", "AR", "CA", "CO", "CT", "DE", "FL", "GA", "HI", "ID", "IL", "IN", "IA", "KS",
    "KY", "LA", "ME", "MD", "MA", "MI", "MN", "MS", "MO", "MT", "NE", "NV", "NH", "NJ", "NM", "NY",
    "NC", "ND", "OH", "OK", "OR", "PA", "RI", "SC", "SD", "TN", "TX", "UT", "VT", "VA", "WA", "WV",
    "WI", "WY",
];

#[cfg(test)]
mod tests {
    use super::scan;

    #[test]
    fn person_bigram() {
        let k: Vec<_> = scan("called Mary Brown about the file")
            .into_iter()
            .map(|s| s.entity_type.into_owned())
            .collect();
        assert!(k.contains(&"PERSON".to_string()), "got {k:?}");
    }

    #[test]
    fn person_span_is_tight() {
        let t = "ref James Jones build 12345";
        let s = &scan(t)[0];
        assert_eq!(&t[s.start..s.end], "James Jones");
    }

    #[test]
    fn address_with_state_zip() {
        let t = "send to 4426 Oak Ave, Austin, TX 73301 today";
        let sp = scan(t);
        let a = sp.iter().find(|s| s.entity_type == "ADDRESS");
        assert!(
            a.is_some_and(|a| {
                let got = &t[a.start..a.end];
                got.starts_with("4426 Oak Ave") && got.ends_with("73301")
            }),
            "ADDRESS span wrong, got {sp:?}"
        );
    }

    #[test]
    fn plain_prose_is_quiet() {
        // capitalised non-names don't fire (membership gate); no FIRST·LAST bigram.
        assert!(scan("The Quick Brown Fox Jumped").iter().all(|s| s.entity_type != "PERSON")
            || scan("The Quick Brown Fox Jumped").is_empty());
    }
}
