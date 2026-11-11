#!/usr/bin/env python3
"""Reads each Presidio arm's supported entity types from the installed registry and writes inventory.json.

    <venv>/bin/python -I inventory.py --out inventory.json

Presidio arms come from run_presidio.build(), so they are exactly the analyzers the timed runs used.
The terredactal entry is taken from the detector source (crates/pii-core/src/detect.rs, non-test part,
regex / checksum / credential / international tiers, without the NER-only names) and is checked
against the corpus output by score.py, which stops if the tool emits a type that is not listed.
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


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", required=True)
    args = ap.parse_args()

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

    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        json.dump({"systems": systems}, f, indent=2, ensure_ascii=False)
        f.write("\n")
    for k, v in systems.items():
        print(k, len(v["native"]), ", ".join(v["native"]))


if __name__ == "__main__":
    main()
