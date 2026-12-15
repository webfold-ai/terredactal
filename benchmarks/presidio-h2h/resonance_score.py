#!/usr/bin/env python3
"""Type-agnostic scorer for a detector that emits one type for everything (the resonance web: `SECRET`).

    python3 resonance_score.py --gold corpus/gold.jsonl --corpus corpus/corpus.jsonl \
        --findings FINDINGS.jsonl --out-md resonance.md --out-json resonance.json

Every prediction counts for every gold type: a gold span is found when a prediction covers at least
half of it (relaxed, as in score.py: greedy one-to-one on the overlap ratio), and a prediction is
right when at least half of its own characters lie inside gold spans of any type (a prediction that
merely touches a gold span is counted separately, as the overlap precision: one span covering a whole
paragraph touches every gold span in it). Hard negatives are the corpus's lookalike spans (score.py's
definition): a prediction overlapping one is a false positive on that negative. Offsets in the findings are UTF-8 bytes and are converted here, as score.py
does for terredactal output. The resonance web works on bytes and a span can end inside a multi-byte
character (the merge drops such a span from the redacted text); here its start is rounded down and its
end up to the character boundary, and the number of snapped spans is reported.
"""

import argparse
import json
from collections import Counter, defaultdict

import score


def load_terredactal_snapped(path, texts):
    """score.load_terredactal, with byte offsets that fall inside a character rounded outward
    (the start down, the end up). Returns the predictions and the number of snapped spans."""
    out, snapped = {}, 0
    for d in score.load_jsonl(path):
        text = texts[d["id"]]
        boundaries = set(score.cp_map(text))  # byte offsets that start a character, plus len(bytes)
        byte_cp = score.cp_map(text)
        n_bytes = len(text.encode("utf-8"))
        preds = []
        for f in d["findings"]:
            s_, e_ = f["start"], f["end"]
            s2, e2 = s_, e_
            while s2 > 0 and s2 not in boundaries:
                s2 -= 1
            while e2 < n_bytes and e2 not in boundaries:
                e2 += 1
            if (s2, e2) != (s_, e_):
                snapped += 1
            preds.append((score.common(f["type"]), byte_cp[s2], byte_cp[e2]))
        out[d["id"]] = preds
    return out, snapped


def match(gold_spans, pred_spans):
    """Greedy one-to-one: each gold span to the prediction that covers most of it (>= 50 %)."""
    cands = []
    for gi, (gs, ge) in enumerate(gold_spans):
        glen = ge - gs
        for pi, (ps, pe) in enumerate(pred_spans):
            ov = min(ge, pe) - max(gs, ps)
            if ov > 0 and 2 * ov >= glen:
                cands.append((-(ov / glen), -ov, gi, pi))
    cands.sort()
    used_g, used_p = set(), set()
    for _, _, gi, pi in cands:
        if gi in used_g or pi in used_p:
            continue
        used_g.add(gi)
        used_p.add(pi)
    return used_g


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gold", required=True)
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--findings", required=True)
    ap.add_argument("--label", default="resonance")
    ap.add_argument("--out-md", required=True)
    ap.add_argument("--out-json", required=True)
    args = ap.parse_args()

    gold, neg = score.load_gold(args.gold)
    texts = score.load_texts(args.corpus)
    preds, snapped = load_terredactal_snapped(args.findings, texts)
    score.check_inventory(args.label, preds, ["SECRET"])

    n_gold = n_pred = n_gold_found = n_pred_right = n_pred_touch = 0
    per_type = defaultdict(lambda: [0, 0])  # type -> [found, gold]
    neg_fp = 0
    neg_fp_by_cat = Counter()
    n_pred_chars = n_gold_chars = 0
    for doc_id, golds in gold.items():
        types = [t for t, _, _ in golds]
        gspans = [(s, e) for _, s, e in golds]
        pspans = [(s, e) for _, s, e in preds.get(doc_id, [])]
        n_gold += len(gspans)
        n_pred += len(pspans)
        n_gold_chars += sum(e - s for s, e in gspans)
        n_pred_chars += sum(e - s for s, e in pspans)
        found = match(gspans, pspans)
        n_gold_found += len(found)
        for gi in found:
            per_type[types[gi]][0] += 1
        for t in types:
            per_type[t][1] += 1
        spans_neg = neg.get(doc_id, [])
        inside = bytearray(len(texts[doc_id]) + 1)
        for gs, ge in gspans:
            for k in range(gs, ge):
                inside[k] = 1
        for ps, pe in pspans:
            if any(min(pe, ge) - max(ps, gs) > 0 for gs, ge in gspans):
                n_pred_touch += 1
            if sum(inside[ps:pe]) * 2 >= (pe - ps):
                n_pred_right += 1
            hit = [c for c, ns, ne in spans_neg if min(pe, ne) - max(ps, ns) > 0]
            if hit:
                neg_fp += 1
                neg_fp_by_cat[hit[0]] += 1

    recall = n_gold_found / n_gold if n_gold else 0.0
    precision = n_pred_right / n_pred if n_pred else 0.0
    touch = n_pred_touch / n_pred if n_pred else 0.0
    f1 = 2 * precision * recall / (precision + recall) if precision + recall else 0.0
    emitted = sorted(score.native_types(preds))
    out = {
        "label": args.label,
        "docs": len(gold),
        "emitted_types": emitted,
        "gold_spans": n_gold,
        "predictions": n_pred,
        "gold_found_relaxed": n_gold_found,
        "predictions_half_inside_gold": n_pred_right,
        "predictions_overlapping_gold": n_pred_touch,
        "recall": recall,
        "precision": precision,
        "overlap_precision": touch,
        "f1": f1,
        "hard_negative_fp": neg_fp,
        "hard_negative_fp_by_category": dict(sorted(neg_fp_by_cat.items())),
        "redacted_chars": n_pred_chars,
        "gold_chars": n_gold_chars,
        "snapped_spans": snapped,
        "per_type": {t: {"found": v[0], "gold": v[1], "recall": v[0] / v[1] if v[1] else 0.0}
                     for t, v in sorted(per_type.items())},
    }
    lines = [
        f"# {args.label}: type-agnostic scores ({len(gold)} documents)",
        "",
        "A gold span is found when a prediction covers at least half of it. A prediction is right when at least half of its characters lie inside gold spans (precision); the overlap column counts every prediction that touches a gold span.",
        "",
        f"Spans whose byte offsets fell inside a multi-byte character, rounded outward for scoring: {snapped} of {n_pred:,}.",
        "",
        "| predictions | gold spans | gold found (recall) | predictions half inside gold (precision) | predictions touching gold (overlap precision) | F1 | hard-negative FP | redacted chars / gold chars |",
        "|---|---|---|---|---|---|---|---|",
        f"| {n_pred:,} | {n_gold:,} | {n_gold_found:,} ({recall:.3f}) | {n_pred_right:,} ({precision:.3f}) | {n_pred_touch:,} ({touch:.3f}) | {f1:.3f} | {neg_fp:,} | {n_pred_chars:,} / {n_gold_chars:,} |",
        "",
        "Hard-negative false positives by category: "
        + (", ".join(f"{k} {v}" for k, v in sorted(neg_fp_by_cat.items())) or "none"),
        "",
        "## Recall per gold type",
        "",
        "| type | gold | found | recall |",
        "|---|---|---|---|",
    ]
    for t, v in sorted(per_type.items()):
        lines.append(f"| {t} | {v[1]:,} | {v[0]:,} | {v[0] / v[1]:.3f} |" if v[1] else f"| {t} | 0 | 0 | - |")
    lines.append("")
    with open(args.out_md, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))
    with open(args.out_json, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=2)
        f.write("\n")
    print("\n".join(lines))


if __name__ == "__main__":
    main()
