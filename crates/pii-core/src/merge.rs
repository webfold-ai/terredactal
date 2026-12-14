//! Internal span type + merge/apply — ported from the `pademelon-pii-worker`.

use std::borrow::Cow;

/// A detected span before it becomes a [`crate::Finding`]. `end` is exclusive; both are byte
/// offsets into the original text. `entity_type` is `'static` for regex hits and owned for NER
/// hits, hence `Cow`.
#[derive(Debug, Clone)]
pub struct Span {
    pub entity_type: Cow<'static, str>,
    pub start: usize,
    pub end: usize,
    pub score: f32,
}

impl Span {
    /// A span with a `'static` label (regex/checksum pass).
    #[must_use]
    pub fn at(entity_type: &'static str, start: usize, end: usize, score: f32) -> Self {
        Self {
            entity_type: Cow::Borrowed(entity_type),
            start,
            end,
            score,
        }
    }

    /// A span with an owned label (NER pass).
    #[must_use]
    pub fn owned(entity_type: String, start: usize, end: usize, score: f32) -> Self {
        Self {
            entity_type: Cow::Owned(entity_type),
            start,
            end,
            score,
        }
    }
}

/// Drop empty/out-of-range spans, then keep a non-overlapping set. On overlap the winner is, in
/// order: earlier start, then **higher score** (a checksum-validated hit beats a looser regex hit
/// at the same place — e.g. an AU Medicare number over a NANP-shaped phone match), then longer
/// span. Result is sorted by `start` and non-overlapping.
#[must_use]
pub fn merge_spans(mut spans: Vec<Span>, text_len: usize) -> Vec<Span> {
    spans.retain(|s| s.start < s.end && s.end <= text_len);
    spans.sort_by(|a, b| {
        a.start
            .cmp(&b.start)
            .then(b.score.total_cmp(&a.score))
            .then(b.end.cmp(&a.end))
    });
    let mut kept: Vec<Span> = Vec::with_capacity(spans.len());
    for s in spans {
        if kept.last().is_none_or(|last| s.start >= last.end) {
            kept.push(s);
        }
    }
    kept
}

/// Contextual NER entity types that represent structured identifier numbers rather than prose
/// spans (`PERSON`, `LOCATION`, `ADDRESS`, `ORGANIZATION`). When one of these overlaps a
/// deterministic span, both passes are classifying the same identifier; the deterministic hit
/// wins and the whole weak identifier span yields instead of leaving a field-label prefix behind.
fn is_identifier_entity(entity_type: &str) -> bool {
    matches!(
        entity_type,
        "DRIVER_LICENCE" | "PASSPORT_NUMBER" | "BANK_ACCOUNT"
    )
}

/// The parts of the `weak` spans (contextual NER hits) that no `strong` span (a deterministic or
/// denylist hit) covers.
///
/// [`merge_spans`] alone lets the earlier start win before the score, so a 0.6 NER span that starts
/// a word before an IBAN, e-mail or phone number would silently delete that checksum-validated
/// hit. Here a strong span always survives and the weak one gives way: a weak span wholly inside a
/// strong one (a name inside an e-mail address or URL) is dropped; a weak identifier span
/// (`DRIVER_LICENCE`, `PASSPORT_NUMBER`, `BANK_ACCOUNT`) that overlaps a strong span is dropped
/// wholesale so a preceding label token (`"TFN"`, `"ACN"`) is not redacted under the wrong type;
/// any other partially overlapping weak span keeps the uncovered part(s), trimmed to their first
/// and last alphanumeric character. A part with no alphanumeric character is dropped.
#[must_use]
pub fn without_covered(weak: Vec<Span>, strong: &[Span], text: &str) -> Vec<Span> {
    let mut cover: Vec<(usize, usize)> = strong
        .iter()
        .filter(|s| s.start < s.end)
        .map(|s| (s.start, s.end))
        .collect();
    cover.sort_unstable();
    let mut out = Vec::with_capacity(weak.len());
    for w in weak {
        if is_identifier_entity(w.entity_type.as_ref())
            && cover.iter().any(|&(cs, ce)| cs < w.end && ce > w.start)
        {
            continue;
        }
        let mut pieces = vec![(w.start, w.end)];
        for &(cs, ce) in &cover {
            if ce <= w.start || cs >= w.end {
                continue;
            }
            let mut next = Vec::with_capacity(pieces.len() + 1);
            for (a, b) in pieces {
                if ce <= a || cs >= b {
                    next.push((a, b));
                    continue;
                }
                if a < cs {
                    next.push((a, cs));
                }
                if ce < b {
                    next.push((ce, b));
                }
            }
            pieces = next;
        }
        for (a, b) in pieces {
            let Some(piece) = text.get(a..b) else {
                continue;
            };
            let lead = piece.len()
                - piece
                    .trim_start_matches(|c: char| !c.is_alphanumeric())
                    .len();
            let trail = piece.len() - piece.trim_end_matches(|c: char| !c.is_alphanumeric()).len();
            if lead + trail >= piece.len() {
                continue;
            }
            out.push(Span {
                entity_type: w.entity_type.clone(),
                start: a + lead,
                end: b - trail,
                score: w.score,
            });
        }
    }
    out
}

/// Build the redacted string: each span becomes `[ENTITY_TYPE]`. `spans` must be the
/// non-overlapping, start-sorted output of [`merge_spans`] (and the offsets must fall on UTF-8
/// char boundaries, which regex matches and located substrings do).
#[must_use]
pub fn apply(text: &str, spans: &[Span]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pos = 0usize;
    for s in spans {
        if s.start < pos
            || s.end > text.len()
            || !text.is_char_boundary(s.start)
            || !text.is_char_boundary(s.end)
        {
            continue; // defensive — merge_spans already enforces this
        }
        out.push_str(&text[pos..s.start]);
        out.push('[');
        out.push_str(&s.entity_type);
        out.push(']');
        pos = s.end;
    }
    out.push_str(&text[pos..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longer_span_wins_on_overlap() {
        let spans = vec![
            Span::at("SHORT", 0, 5, 0.6),
            Span::at("LONG", 0, 10, 1.0),
            Span::at("AFTER", 10, 15, 1.0),
        ];
        let merged = merge_spans(spans, 20);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].entity_type, "LONG");
        assert_eq!(merged[1].entity_type, "AFTER");
    }

    #[test]
    fn apply_replaces_with_labels() {
        let text = "a 1.2.3.4 b";
        let merged = merge_spans(vec![Span::at("IP_ADDRESS", 2, 9, 0.9)], text.len());
        assert_eq!(apply(text, &merged), "a [IP_ADDRESS] b");
    }

    #[test]
    fn weak_span_inside_a_strong_one_is_dropped() {
        let text = "mail zoe.chen@example.com now";
        let strong = vec![Span::at("EMAIL_ADDRESS", 5, 25, 1.0)];
        let weak = vec![
            Span::owned("PERSON".to_owned(), 5, 8, 0.6),
            Span::owned("PERSON".to_owned(), 9, 13, 0.6),
        ];
        assert!(without_covered(weak, &strong, text).is_empty());
    }

    #[test]
    fn weak_span_that_starts_earlier_does_not_delete_a_strong_one() {
        // "Contact Zoe Chen 0412 345 678": the NER hit swallows the phone number
        let text = "Contact Zoe Chen 0412 345 678 today";
        let strong = vec![Span::at("PHONE_NUMBER", 17, 29, 0.9)];
        let weak = vec![Span::owned("PERSON".to_owned(), 8, 29, 0.6)];
        // merge_spans alone keeps the earlier-starting weak span and drops the phone number
        let mut both = strong.clone();
        both.extend(weak.clone());
        assert_eq!(merge_spans(both, text.len())[0].entity_type, "PERSON");
        // with the strong span taking precedence, the name is trimmed and the phone number stays
        let mut all = strong;
        all.extend(without_covered(weak, &all, text));
        let merged = merge_spans(all, text.len());
        assert_eq!(merged.len(), 2);
        assert_eq!(
            apply(text, &merged),
            "Contact [PERSON] [PHONE_NUMBER] today"
        );
    }

    #[test]
    fn weak_span_split_by_a_strong_one_keeps_both_sides() {
        let text = "Ann 0412345678 Lee";
        let strong = vec![Span::at("PHONE_NUMBER", 4, 14, 0.9)];
        let weak = vec![Span::owned("PERSON".to_owned(), 0, 18, 0.6)];
        let out = without_covered(weak, &strong, text);
        let got: Vec<_> = out.iter().map(|s| (s.start, s.end)).collect();
        assert_eq!(got, [(0, 3), (15, 18)]);
    }

    #[test]
    fn weak_span_far_from_strong_ones_is_untouched() {
        let text = "Zoe Chen, 0412 345 678";
        let strong = vec![Span::at("PHONE_NUMBER", 10, 22, 0.9)];
        let weak = vec![Span::owned("PERSON".to_owned(), 0, 8, 0.6)];
        let out = without_covered(weak, &strong, text);
        assert_eq!((out[0].start, out[0].end), (0, 8));
    }

    #[test]
    fn weak_identifier_overlapping_strong_span_is_dropped_wholesale() {
        let text = "TFN 123456782, passport P1234567";
        let strong = vec![Span::at("AU_TFN", 4, 13, 1.0)];
        let weak = vec![
            Span::owned("DRIVER_LICENCE".to_owned(), 0, 13, 0.6),
            Span::owned("PASSPORT_NUMBER".to_owned(), 0, 13, 0.6),
            Span::owned("BANK_ACCOUNT".to_owned(), 0, 13, 0.6),
            Span::owned("PASSPORT_NUMBER".to_owned(), 24, 32, 0.6),
        ];
        let out = without_covered(weak, &strong, text);
        let got: Vec<(&str, usize, usize)> = out
            .iter()
            .map(|s| (s.entity_type.as_ref(), s.start, s.end))
            .collect();
        assert_eq!(got, [("PASSPORT_NUMBER", 24, 32)]);
    }

    #[test]
    fn out_of_range_spans_dropped() {
        let merged = merge_spans(
            vec![Span::at("X", 5, 5, 1.0), Span::at("Y", 3, 100, 1.0)],
            10,
        );
        assert!(merged.is_empty());
    }
}
