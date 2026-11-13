#!/usr/bin/env python3
"""Reads each Presidio arm's supported entity types from the installed registry and writes inventory.json.

    <venv>/bin/python -I inventory.py --out inventory.json
    python3 inventory.py --out inventory.json --terredactal-only     # no Presidio needed

Presidio arms come from run_presidio.build(), so they are exactly the analyzers the timed runs used.
The terredactal-det entry is taken from the detector source (crates/pii-core/src/detect.rs, non-test part,
regex / checksum / credential / international tiers, without the NER-only names) and is checked
against the corpus output by score.py, which stops if the tool emits a type that is not listed.
The terredactal-ner entry is terredactal-det plus every type the NER tier can emit: the string values
returned by normalize_entity() in crates/pii-core/src/ner.rs (the GLiNER label -> entity type map).
--terredactal-only rewrites just the two terredactal entries of an existing inventory.json, so the
Presidio entries stay exactly as generated with the Presidio venv (which is not needed for this).
"""

import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)


def terredactal_det_native():
    src_path = os.path.join(HERE, "..", "..", "crates", "pii-core", "src", "detect.rs")
    import re

    src = open(src_path, encoding="utf-8").read().split("#[cfg(test)]")[0]
    names = set(re.findall(r'"([A-Z][A-Z0-9]*(?:_[A-Z0-9]+)*)"', src))
    drop = {"PERSON", "ORGANIZATION", "LONG", "SHORT", "AFTER", "PAT", "JWT"}
    return sorted(n for n in names if not n.startswith("PII_") and n not in drop and len(n) > 2)


def terredactal_ner_native():
    import re

    src_path = os.path.join(HERE, "..", "..", "crates", "pii-core", "src", "ner.rs")
    src = open(src_path, encoding="utf-8").read()
    body = src.split("pub fn normalize_entity", 1)[1].split("// ── with the `ner` feature", 1)[0]
    names = set(re.findall(r'"([A-Z][A-Z0-9_]+)"\.to_owned\(\)', body))
    return sorted(set(terredactal_det_native()) | names)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    ap.add_argument("--terredactal-only", action="store_true")
    args = ap.parse_args()

    if args.terredactal_only:
        with open(args.out, encoding="utf-8") as f:
            inv = json.load(f)
        inv["systems"]["terredactal-det"] = {"native": terredactal_det_native(), "source": "crates/pii-core/src/detect.rs"}
        inv["systems"]["terredactal-ner"] = {"native": terredactal_ner_native(), "source": "detect.rs + ner.rs normalize_entity"}
        with open(args.out, "w", encoding="utf-8", newline="\n") as f:
            json.dump(inv, f, indent=2, ensure_ascii=False)
            f.write("\n")
        for k in ("terredactal-det", "terredactal-ner"):
            print(k, len(inv["systems"][k]["native"]), ", ".join(inv["systems"][k]["native"]))
        return

    import run_presidio  # noqa: E402  (sets the no-network guard, same as the timed runs)

    systems = {}
    for arm in ("default", "au", "patterns"):
        analyzer = run_presidio.build(arm)
        natives = sorted(analyzer.get_supported_entities(language="en"))
        systems[f"presidio-{arm}"] = {
            "native": natives,
            "recognizers": sorted({type(r).__name__ for r in analyzer.registry.get_recognizers(language="en", all_fields=True)}),
        }
    systems["terredactal-det"] = {"native": terredactal_det_native(), "source": "crates/pii-core/src/detect.rs"}
    systems["terredactal-ner"] = {"native": terredactal_ner_native(), "source": "detect.rs + ner.rs normalize_entity"}

    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        json.dump({"systems": systems}, f, indent=2, ensure_ascii=False)
        f.write("\n")
    for k, v in systems.items():
        print(k, len(v["native"]), ", ".join(v["native"]))


if __name__ == "__main__":
    main()
