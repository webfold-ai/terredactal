//! Internal span type + merge/apply — ported from the `pademelon-pii-worker`.

use std::borrow::Cow;
use std::collections::HashMap;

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

/// What to do with a detected span when building the redacted string.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactAction {
    /// Leave the original text unchanged.
    Show,
    /// Replace with `[ENTITY_TYPE]`.
    Redact,
}

impl Default for RedactAction {
    fn default() -> Self { Self::Redact }
}

/// Per-label redaction policy. Labels not listed default to [`RedactAction::Redact`].
#[derive(Debug, Clone, Default)]
pub struct LabelPolicy {
    actions: HashMap<String, RedactAction>,
}

impl LabelPolicy {
    /// An empty policy: every label is redacted.
    #[must_use]
    pub fn new() -> Self { Self::default() }

    /// Set the action for a label.
    pub fn set(&mut self, label: impl Into<String>, action: RedactAction) {
        self.actions.insert(label.into(), action);
    }

    /// Lookup the action for a label.
    #[must_use]
    pub fn action(&self, label: &str) -> RedactAction {
        self.actions.get(label).copied().unwrap_or_default()
    }

    /// Build from env: `PII_POLICY_SHOW=label1,label2` and `PII_POLICY_REDACT=label3`.
    /// Defaults every label to [`RedactAction::Redact`].
    pub fn from_env() -> Self {
        let mut policy = Self::new();
        if let Ok(v) = std::env::var("PII_POLICY_SHOW") {
            for label in v.split(',') {
                let label = label.trim();
                if !label.is_empty() { policy.set(label, RedactAction::Show); }
            }
        }
        if let Ok(v) = std::env::var("PII_POLICY_REDACT") {
            for label in v.split(',') {
                let label = label.trim();
                if !label.is_empty() { policy.set(label, RedactAction::Redact); }
            }
        }
        policy
    }

    /// Parse a map of label → action string (`"show"` / `"redact"`). Unknown action strings are
    /// ignored; missing labels default to [`RedactAction::Redact`].
    pub fn from_map(map: &std::collections::HashMap<String, String>) -> Self {
        let mut policy = Self::new();
        for (label, action) in map {
            match action.trim().to_ascii_lowercase().as_str() {
                "show" => policy.set(label, RedactAction::Show),
                "redact" => policy.set(label, RedactAction::Redact),
                _ => {}
            }
        }
        policy
    }
}

/// Build the redacted string: each span becomes `[ENTITY_TYPE]`. `spans` must be the
/// non-overlapping, start-sorted output of [`merge_spans`] (and the offsets must fall on UTF-8
/// char boundaries, which regex matches and located substrings do).
#[must_use]
pub fn apply(text: &str, spans: &[Span]) -> String {
    apply_with_policy(text, spans, &LabelPolicy::new())
}

/// Build the redacted string with a per-label policy. Spans with action [`RedactAction::Show`] are
/// left unchanged; spans with action [`RedactAction::Redact`] become `[ENTITY_TYPE]`.
#[must_use]
pub fn apply_with_policy(text: &str, spans: &[Span], policy: &LabelPolicy) -> String {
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
        match policy.action(&s.entity_type) {
            RedactAction::Show => {
                out.push_str(&text[s.start..s.end]);
            }
            RedactAction::Redact => {
                out.push('[');
                out.push_str(&s.entity_type);
                out.push(']');
            }
        }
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
    fn out_of_range_spans_dropped() {
        let merged = merge_spans(
            vec![Span::at("X", 5, 5, 1.0), Span::at("Y", 3, 100, 1.0)],
            10,
        );
        assert!(merged.is_empty());
    }
}
