#!/usr/bin/env python3
"""One scorer for both tools. Reads gold, the corpus text and each tool's findings; writes markdown and JSON.

    python3 score.py --gold corpus/gold.jsonl --corpus corpus/corpus.jsonl \
        --inventory inventory.json \
        --run presidio-default=presidio:FINDINGS.gz \
        --run terredactal-det=terredactal:FINDINGS.jsonl \
        --pair presidio-default:terredactal-det \
        --out-md results.md --out-json results.json

Definitions (all offsets are code points after conversion):

  Matching        one-to-one per document and per type. Exact: identical [start, end). Relaxed: same
                  type and overlap >= 50% of the gold span's length; greedy, best overlap ratio first,
                  so one prediction can satisfy at most one gold span and vice versa.
  Metrics         P = TP / predictions (0 when there are none), R = TP / gold, F1 = 2PR / (P + R).
                  Micro-averaged = sums of TP, predictions and gold over the types in the set.
  Scored set      For a pair (A, B), the headline scores only the types that are gold in the corpus
                  AND supported by both A and B. A type supported by one tool only is reported in its
                  own table and is not a miss for the other tool.
  Supported       Each tool's supported set comes from inventory.json (native names, mapped to common
                  names). Every native type that a tool actually emits must appear in its inventory;
                  otherwise the scorer stops.
  Hard negatives  A prediction of a scored type that overlaps a hard-negative span by at least one
                  code point is a false positive on that negative. Counted per negative category.
  Self-check      The gold, fed back as predictions, must score 1.000 everywhere, and for every type the
                  exact TP must be <= the relaxed TP.
"""

import argparse
import gzip
import json
import sys
from collections import Counter, defaultdict

# Native name -> common name. Anything not listed is already a common name.
NATIVE_TO_COMMON = {"EMAIL_ADDRESS": "EMAIL", "PHONE_NUMBER": "PHONE", "IBAN_CODE": "IBAN"}


def common(t):
    return NATIVE_TO_COMMON.get(t, t)


def load_jsonl(path):
    with open(path, encoding="utf-8") as f:
        return [json.loads(line) for line in f if line.strip()]


def cp_map(text):
    """UTF-8 byte offset -> code point index. Offsets that fall inside a character raise."""
    m = {}
    cp = bi = 0
    for ch in text:
        m[bi] = cp
        bi += len(ch.encode("utf-8"))
        cp += 1
    m[bi] = cp
    return m


def load_gold(path):
    gold, neg = {}, {}
    for d in load_jsonl(path):
        gold[d["id"]] = [(common(e["type"]), e["start"], e["end"]) for e in d["entities"]]
        neg[d["id"]] = [(n["category"], n["start"], n["end"]) for n in d["negatives"]]
    return gold, neg


def load_texts(path):
    return {d["id"]: d["text"] for d in load_jsonl(path)}


def load_presidio(path, texts):
    """Presidio findings are already code-point offsets. Threshold 0.0 is Presidio's default."""
    out = {}
    with gzip.open(path, "rt", encoding="utf-8") as f:
        for line in f:
            d = json.loads(line)
            out[d["id"]] = [(common(t), s, e) for t, s, e, _ in d["resolved"]["0.0"]]
    return out


def load_terredactal(path, texts):
    """terredactal findings are UTF-8 byte offsets; converted here, and a non-boundary offset is an error."""
    out = {}
    for d in load_jsonl(path):
        m = cp_map(texts[d["id"]])
        preds = []
        for f in d["findings"]:
            try:
                preds.append((common(f["type"]), m[f["start"]], m[f["end"]]))
            except KeyError as exc:
                raise SystemExit(f"{d['id']}: byte offset {exc} is not a character boundary") from None
        out[d["id"]] = preds
    return out


def native_types(preds_by_doc):
    return {t for ps in preds_by_doc.values() for (t, _, _) in ps}


def match_counts(golds, preds, relaxed):
    """Per-type (tp, n_pred, n_gold) with one-to-one matching inside one document."""
    res = defaultdict(lambda: [0, 0, 0])
    gby, pby = defaultdict(list), defaultdict(list)
    for t, s, e in golds:
        gby[t].append((s, e))
    for t, s, e in preds:
        pby[t].append((s, e))
    for t in set(gby) | set(pby):
        G, P = gby.get(t, []), pby.get(t, [])
        res[t][1] += len(P)
        res[t][2] += len(G)
        if not relaxed:
            left = Counter(P)
            for g in G:
                if left[g] > 0:
                    left[g] -= 1
                    res[t][0] += 1
            continue
        cands = []
        for gi, (gs, ge) in enumerate(G):
            glen = ge - gs
            for pi, (ps, pe) in enumerate(P):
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
            res[t][0] += 1
    return res


def score_all(gold, preds, relaxed):
    """Aggregate per-type counts over all documents."""
    tot = defaultdict(lambda: [0, 0, 0])
    for doc_id, golds in gold.items():
        counts = match_counts(golds, preds.get(doc_id, []), relaxed)
        for t, (tp, npred, ng) in counts.items():
            tot[t][0] += tp
            tot[t][1] += npred
            tot[t][2] += ng
    return tot


def prf(tp, npred, ng):
    p = tp / npred if npred else 0.0
    r = tp / ng if ng else 0.0
    f = 2 * p * r / (p + r) if p + r else 0.0
    return p, r, f


def micro(tot, types):
    tp = sum(tot[t][0] for t in types)
    npred = sum(tot[t][1] for t in types)
    ng = sum(tot[t][2] for t in types)
    return prf(tp, npred, ng) + (tp, npred, ng)


def hard_negative_fp(preds, neg, types):
    """Predictions of `types` overlapping a hard-negative span: total and per category."""
    per_cat = Counter()
    total = 0
    for doc_id, ps in preds.items():
        spans = neg.get(doc_id, [])
        for t, s, e in ps:
            if t not in types:
                continue
            hit = [c for c, ns, ne in spans if min(e, ne) - max(s, ns) > 0]
            if hit:
                total += 1
                per_cat[hit[0]] += 1
    return total, dict(sorted(per_cat.items()))


def fmt(x):
    return f"{x:.3f}"


def self_check(gold, supported):
    for relaxed in (False, True):
        tot = score_all(gold, gold, relaxed)
        for t in supported:
            if tot[t][2] == 0:
                continue
            p, r, f = prf(*tot[t])
            assert (p, r, f) == (1.0, 1.0, 1.0), (t, relaxed, tot[t])
    ex = score_all(gold, gold, False)
    rl = score_all(gold, gold, True)
    for t in ex:
        assert ex[t][0] <= rl[t][0], t
    return "self-check ok: gold vs gold = 1.000 for every type; exact TP <= relaxed TP"


def check_inventory(name, preds, native_supported):
    emitted = native_types(preds)  # already mapped to common names
    extra = sorted(emitted - {common(t) for t in native_supported})
    if extra:
        raise SystemExit(f"{name} emits types missing from its inventory: {extra}")
    return sorted(emitted)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--gold", required=True)
    ap.add_argument("--corpus", required=True)
    ap.add_argument("--inventory", required=True)
    ap.add_argument("--run", action="append", required=True, help="NAME=KIND:PATH, KIND is presidio|terredactal")
    ap.add_argument("--pair", action="append", required=True, help="PRESIDIO_RUN:TERREDACTAL_RUN")
    ap.add_argument("--out-md", required=True)
    ap.add_argument("--out-json", required=True)
    args = ap.parse_args()

    gold, neg = load_gold(args.gold)
    texts = load_texts(args.corpus)
    with open(args.inventory, encoding="utf-8") as f:
        inv = json.load(f)["systems"]

    runs = {}
    for spec in args.run:
        name, rest = spec.split("=", 1)
        kind, path = rest.split(":", 1)
        preds = load_presidio(path, texts) if kind == "presidio" else load_terredactal(path, texts)
        ikey = name if name in inv else name.removesuffix("-before-cues")  # a second build of the same system
        emitted = check_inventory(name, preds, inv[ikey]["native"])
        supported = {common(t) for t in inv[ikey]["native"]}
        runs[name] = {"preds": preds, "supported": supported, "emitted_native": emitted}

    gold_types = {t for gs in gold.values() for (t, _, _) in gs}
    self_msg = self_check(gold, gold_types)

    lines = [f"# Scores ({len(gold)} documents)", "", self_msg, ""]
    out = {"docs": len(gold), "self_check": self_msg, "pairs": [], "single": {}, "per_type": {}}

    def row(label, tot_types, tot_ex, tot_rl, preds, neg_types):
        pe = micro(tot_ex, tot_types)
        pr = micro(tot_rl, tot_types)
        nfp, cats = hard_negative_fp(preds, neg, set(tot_types))
        return {
            "system": label,
            "exact": {"P": pe[0], "R": pe[1], "F1": pe[2], "tp": pe[3], "pred": pe[4], "gold": pe[5]},
            "relaxed": {"P": pr[0], "R": pr[1], "F1": pr[2], "tp": pr[3], "pred": pr[4], "gold": pr[5]},
            "neg_fp": nfp,
            "neg_fp_by_category": cats,
        }

    for pair in args.pair:
        a_name, b_name = pair.split(":", 1)
        A, B = runs[a_name], runs[b_name]
        S = sorted(gold_types & A["supported"] & B["supported"])
        only_a = sorted((gold_types & A["supported"]) - B["supported"])
        only_b = sorted((gold_types & B["supported"]) - A["supported"])
        ex = {n: score_all(gold, runs[n]["preds"], False) for n in (a_name, b_name)}
        rl = {n: score_all(gold, runs[n]["preds"], True) for n in (a_name, b_name)}
        rows = [row(n, S, ex[n], rl[n], runs[n]["preds"], S) for n in (a_name, b_name)]
        pair_out = {"pair": pair, "scored_types": S, "rows": rows,
                    "only": {a_name: only_a, b_name: only_b}}
        lines += [f"## Headline: {a_name} vs {b_name}", "",
                  f"Scored types ({len(S)}): {', '.join(S)}", "",
                  "| system | exact P | exact R | exact F1 | relaxed P | relaxed R | relaxed F1 | gold | hard-neg FP |",
                  "|---|---|---|---|---|---|---|---|---|"]
        for r_ in rows:
            e, x = r_["exact"], r_["relaxed"]
            lines.append(f"| {r_['system']} | {fmt(e['P'])} | {fmt(e['R'])} | {fmt(e['F1'])} | "
                         f"{fmt(x['P'])} | {fmt(x['R'])} | {fmt(x['F1'])} | {e['gold']} | {r_['neg_fp']} |")
        lines.append("")
        for name, types, label in ((a_name, only_a, a_name), (b_name, only_b, b_name)):
            if not types:
                continue
            lines += [f"Supported by {label} only (not scored against the other tool): {', '.join(types)}", "",
                      "| type | gold | exact P | exact R | exact F1 | relaxed R | relaxed F1 |",
                      "|---|---|---|---|---|---|---|"]
            for t in types:
                e = prf(*ex[name][t])
                r_ = prf(*rl[name][t])
                lines.append(f"| {t} | {ex[name][t][2]} | {fmt(e[0])} | {fmt(e[1])} | {fmt(e[2])} | "
                             f"{fmt(r_[1])} | {fmt(r_[2])} |")
            lines.append("")
            pair_out.setdefault("only_rows", {})[label] = [
                {"type": t, "gold": ex[name][t][2], "exact": prf(*ex[name][t]), "relaxed": prf(*rl[name][t])}
                for t in types
            ]
        out["pairs"].append(pair_out)

    # Per-type tables over every gold type, each system on its own supported set.
    names = list(runs)
    ex_all = {n: score_all(gold, runs[n]["preds"], False) for n in names}
    rl_all = {n: score_all(gold, runs[n]["preds"], True) for n in names}
    for mode, tot_all in (("exact", ex_all), ("relaxed", rl_all)):
        lines += [f"## Per type, {mode} match", "",
                  "| type | gold | " + " | ".join(f"{n} P / R / F1" for n in names) + " |",
                  "|---|---|" + "---|" * len(names)]
        for t in sorted(gold_types):
            cells = []
            for n in names:
                if t not in runs[n]["supported"]:
                    cells.append("n/a")
                    continue
                p, r, f = prf(*tot_all[n][t])
                cells.append(f"{fmt(p)} / {fmt(r)} / {fmt(f)}")
            ng = ex_all[names[0]][t][2]
            lines.append(f"| {t} | {ng} | " + " | ".join(cells) + " |")
        lines.append("")
        out["per_type"][mode] = {
            n: {t: {"P": prf(*tot_all[n][t])[0], "R": prf(*tot_all[n][t])[1], "F1": prf(*tot_all[n][t])[2],
                    "tp": tot_all[n][t][0], "pred": tot_all[n][t][1], "gold": tot_all[n][t][2]}
                for t in gold_types if t in runs[n]["supported"]}
            for n in names
        }

    lines += ["## Emitted native types (per system, over the whole corpus)", ""]
    for n in names:
        lines.append(f"- {n}: {', '.join(runs[n]['emitted_native'])}")
    lines.append("")

    with open(args.out_md, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))
    with open(args.out_json, "w", encoding="utf-8", newline="\n") as f:
        json.dump(out, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print("\n".join(lines))


if __name__ == "__main__":
    sys.exit(main())
