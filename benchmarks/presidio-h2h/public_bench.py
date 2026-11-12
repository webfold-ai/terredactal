#!/usr/bin/env python3
"""Turns public PII / NER corpora into the corpus.jsonl / gold.jsonl / groups.json layout that handset_report.py scores.

    python3 -I public_bench.py --data DATA_DIR --out SETS_DIR [--only conll,ai300,...]

DATA_DIR holds one directory per corpus (downloaded from the sources in README.md, never committed: some licences forbid
redistribution). Needs pyarrow for the parquet files and faker for SPY (see `--help` of nothing: `pip install pyarrow faker`).
Every sample is drawn with a fixed seed, so the sets are reproducible from the downloads. The label mappings are the whole
of the conversion and are written down here, before any tool is run on any of the corpora:

  corpus     gold PERSON            gold LOCATION                 other scored types                       ignore regions
  conll      PER                    LOC                           -                                        -
  ai300      GIVENNAME1/2,          CITY, STATE, COUNTRY          EMAIL, TEL->PHONE, IP->IP_ADDRESS        STREET, BUILDING, SECADDRESS, POSTCODE
             LASTNAME1/2/3
  ai400      GIVENNAME, SURNAME     CITY                          EMAIL, TELEPHONENUM->PHONE,              STREET, BUILDINGNUM, ZIPCODE
                                                                  CREDITCARDNUMBER->CREDIT_CARD
  gretel     first_name, last_name, city, country, state          email, phone_number->PHONE, ipv4/ipv6->  address, street_address, postcode
             name                                                 IP_ADDRESS, credit_card_number->
                                                                  CREDIT_CARD, url, ssn->US_SSN
  spy        NAME                   -                             EMAIL, PHONE_NUM->PHONE, URL             -
  tab        PERSON                 LOC                           -                                        -

Adjacent PERSON parts (given name + surname, separated by one space) become one gold span, because both tools emit one
span for "Jane Smith". "Ignore regions" are spans of location-like kinds that a tool may report as LOCATION without it being
a mistake in the corpus's own terms; a prediction that overlaps one and is not a gold span is not counted (handset_report.py).
Types a corpus does not annotate are not scored for it. Nothing else is ignored: a PERSON predicted on an organisation name
is a false positive.
"""

import argparse
import ast
import json
import os
import random
import re

SEED = 20261112


def write_set(out, name, docs, golds, groups=None):
    d = os.path.join(out, name)
    os.makedirs(d, exist_ok=True)
    for fn, rows in (("corpus.jsonl", docs), ("gold.jsonl", golds)):
        with open(os.path.join(d, fn), "w", encoding="utf-8", newline="\n") as f:
            for r in rows:
                f.write(json.dumps(r, ensure_ascii=False) + "\n")
    with open(os.path.join(d, "groups.json"), "w", encoding="utf-8", newline="\n") as f:
        json.dump(groups or {r["id"]: "sample" for r in docs}, f)
    n = {}
    for g in golds:
        for e in g["entities"]:
            n[e["type"]] = n.get(e["type"], 0) + 1
    print(f"{name}: {len(docs)} documents, {sum(len(r['text']) for r in docs)} chars, gold {n}")


def merge_adjacent(ents, text, types=("PERSON",), gap=" "):
    """Joins consecutive spans of one type whose gap is exactly `gap` (given name + surname)."""
    ents = sorted(ents, key=lambda e: (e["start"], e["end"]))
    out = []
    for e in ents:
        if out and e["type"] in types and out[-1]["type"] == e["type"] and text[out[-1]["end"] : e["start"]] == gap:
            out[-1] = {"type": e["type"], "start": out[-1]["start"], "end": e["end"]}
        else:
            out.append(dict(e))
    return out


def dedupe(ents):
    """Longest-first greedy removal of overlapping spans of the same type."""
    out = []
    for e in sorted(ents, key=lambda e: (-(e["end"] - e["start"]), e["start"])):
        if not any(o["type"] == e["type"] and e["start"] < o["end"] and o["start"] < e["end"] for o in out):
            out.append(e)
    return sorted(out, key=lambda e: e["start"])


def sample(rows, n, salt):
    rows = list(rows)
    random.Random(f"{SEED}:{salt}").shuffle(rows)
    return rows[:n]


def conll(data, out, n):
    import pyarrow.parquet as pq

    rows = pq.read_table(os.path.join(data, "conll", "test.parquet")).to_pylist()
    rows = [r for r in rows if r["tokens"] and r["tokens"][0] != "-DOCSTART-"]
    docs, golds = [], []
    for k, r in enumerate(sample(rows, n, "conll")):
        text, ents, pos = [], [], 0
        i = 0
        toks, tags = r["tokens"], r["ner_tags"]
        spans = []
        while i < len(toks):
            t = tags[i]
            if t in (1, 5):  # B-PER, B-LOC
                j = i + 1
                while j < len(toks) and tags[j] == t + 1:
                    j += 1
                spans.append((i, j, "PERSON" if t == 1 else "LOCATION"))
                i = j
            else:
                i += 1
        starts = {}
        for idx, tok in enumerate(toks):
            starts[idx] = pos
            text.append(tok)
            pos += len(tok) + 1
        s = " ".join(toks)
        for i, j, ty in spans:
            ents.append({"type": ty, "start": starts[i], "end": starts[j - 1] + len(toks[j - 1])})
        docs.append({"id": f"c{k:05d}", "text": s})
        golds.append({"id": f"c{k:05d}", "entities": ents, "negatives": []})
    write_set(out, "conll", docs, golds)


AI300_PERSON = {"GIVENNAME1", "GIVENNAME2", "LASTNAME1", "LASTNAME2", "LASTNAME3"}
AI300 = {"CITY": "LOCATION", "STATE": "LOCATION", "COUNTRY": "LOCATION", "EMAIL": "EMAIL", "TEL": "PHONE", "IP": "IP_ADDRESS"}
AI300_IGN = {"STREET", "BUILDING", "SECADDRESS", "POSTCODE"}
AI400_PERSON = {"GIVENNAME", "SURNAME"}
AI400 = {"CITY": "LOCATION", "EMAIL": "EMAIL", "TELEPHONENUM": "PHONE", "CREDITCARDNUMBER": "CREDIT_CARD"}
AI400_IGN = {"STREET", "BUILDINGNUM", "ZIPCODE"}


def ai4privacy(data, out, n, folder, name, person, mapping, ign):
    rows = [json.loads(l) for l in open(os.path.join(data, folder, "val_en.jsonl"), encoding="utf-8")]
    docs, golds = [], []
    for k, r in enumerate(sample(rows, n, name)):
        text = r["source_text"]
        ents, ignore = [], []
        for m in r["privacy_mask"]:
            if text[m["start"] : m["end"]] != m["value"]:
                continue
            if m["label"] in person:
                ents.append({"type": "PERSON", "start": m["start"], "end": m["end"]})
            elif m["label"] in mapping:
                ents.append({"type": mapping[m["label"]], "start": m["start"], "end": m["end"]})
            elif m["label"] in ign:
                ignore.append([m["start"], m["end"]])
        did = f"{name[0]}{k:05d}"
        docs.append({"id": did, "text": text})
        golds.append({"id": did, "entities": merge_adjacent(ents, text), "negatives": [], "ignore": ignore})
    write_set(out, name, docs, golds)


GRETEL = {"first_name": "PERSON", "last_name": "PERSON", "name": "PERSON", "city": "LOCATION", "country": "LOCATION",
          "state": "LOCATION", "email": "EMAIL", "phone_number": "PHONE", "ipv4": "IP_ADDRESS", "ipv6": "IP_ADDRESS",
          "credit_card_number": "CREDIT_CARD", "url": "URL", "ssn": "US_SSN"}
GRETEL_IGN = {"address", "street_address", "postcode"}


def gretel(data, out, n):
    import pyarrow.parquet as pq

    rows = pq.read_table(os.path.join(data, "gretel", "test.parquet")).to_pylist()
    docs, golds = [], []
    for k, r in enumerate(sample(rows, n, "gretel")):
        text = r["text"]
        raw = r["entities"]
        items = ast.literal_eval(raw) if isinstance(raw, str) else raw
        ents, ignore = [], []
        for it in items:
            for ty in it["types"]:
                for m in re.finditer(re.escape(it["entity"]), text):
                    if ty in GRETEL:
                        ents.append({"type": GRETEL[ty], "start": m.start(), "end": m.end()})
                    elif ty in GRETEL_IGN:
                        ignore.append([m.start(), m.end()])
        did = f"g{k:05d}"
        docs.append({"id": did, "text": text})
        golds.append({"id": did, "entities": merge_adjacent(dedupe(ents), text), "negatives": [], "ignore": ignore})
    write_set(out, "gretel", docs, golds, {d["id"]: r["domain"] for d, r in zip(docs, sample(rows, n, "gretel"))})


def spy(data, out, n):
    from faker import Faker

    fk = Faker()
    Faker.seed(42)
    random.seed(42)
    funcs = {"EMAIL": [fk.ascii_email, fk.ascii_free_email], "NAME": [fk.name], "URL": [lambda: fk.uri(deep=1), lambda: fk.uri(deep=2)],
             "PHONE_NUM": [fk.phone_number]}
    typ = {"EMAIL": "EMAIL", "NAME": "PERSON", "URL": "URL", "PHONE_NUM": "PHONE"}
    docs, golds, groups = [], [], {}
    for dom, fn in (("legal", "legal.jsonl"), ("medical", "med.jsonl")):
        rows = [json.loads(l) for l in open(os.path.join(data, "spy", fn), encoding="utf-8")]
        for r in sample(rows, n // 2, "spy" + dom):
            text, ents = [], []
            pos = 0
            for tok, tag, ws in zip(r["tokens"], r["ent_tags"], r["trailing_whitespaces"]):
                kind = tag[2:] if tag.startswith("B-") else None
                if kind in funcs:
                    val = random.choice(funcs[kind])()
                    s = pos
                    text.append(val)
                    pos += len(val)
                    if kind in typ:
                        ents.append({"type": typ[kind], "start": s, "end": pos})
                else:
                    text.append(tok.rstrip() if ws and tok.endswith(" ") else tok)
                    pos += len(text[-1])
                if ws:
                    text.append(" ")
                    pos += 1
            did = f"s{len(docs):05d}"
            docs.append({"id": did, "text": "".join(text)})
            golds.append({"id": did, "entities": ents, "negatives": []})
            groups[did] = dom
    write_set(out, "spy", docs, golds, groups)


def tab(data, out, n):
    import pyarrow.parquet as pq

    rows = pq.read_table(os.path.join(data, "tab", "test.parquet")).to_pylist()
    docs, golds = [], []
    for k, r in enumerate(sample(rows, n, "tab")):
        ann = r["annotations"]
        ann = ast.literal_eval(ann) if isinstance(ann, str) else ann
        first = next(k for k in sorted(ann) if ann[k])  # the first annotator who has annotations
        a1 = ann[first]["entity_mentions"]
        ents = [{"type": {"PERSON": "PERSON", "LOC": "LOCATION"}[m["entity_type"]], "start": m["start_offset"], "end": m["end_offset"]}
                for m in a1 if m["entity_type"] in ("PERSON", "LOC")]
        did = f"t{k:03d}"
        docs.append({"id": did, "text": r["text"]})
        golds.append({"id": did, "entities": dedupe(ents), "negatives": []})
    write_set(out, "tab", docs, golds)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--data", required=True)
    ap.add_argument("--out", required=True)
    ap.add_argument("--only", default="conll,ai300,ai400,gretel,spy,tab")
    ap.add_argument("--n", default="conll=1000,ai300=250,ai400=400,gretel=400,spy=40,tab=4", help="documents sampled per corpus")
    a = ap.parse_args()
    n = {k: int(v) for k, v in (x.split("=") for x in a.n.split(","))}
    for name in a.only.split(","):
        if name == "conll":
            conll(a.data, a.out, n["conll"])
        elif name == "ai300":
            ai4privacy(a.data, a.out, n["ai300"], "ai300", "ai300", AI300_PERSON, AI300, AI300_IGN)
        elif name == "ai400":
            ai4privacy(a.data, a.out, n["ai400"], "ai400", "ai400", AI400_PERSON, AI400, AI400_IGN)
        elif name == "gretel":
            gretel(a.data, a.out, n["gretel"])
        elif name == "spy":
            spy(a.data, a.out, n["spy"])
        elif name == "tab":
            tab(a.data, a.out, n["tab"])
        else:
            raise SystemExit(f"unknown corpus {name}")


if __name__ == "__main__":
    main()
