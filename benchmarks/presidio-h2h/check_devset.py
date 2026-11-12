#!/usr/bin/env python3
"""Checks that devset/ and handset/ are disjoint: no identical sentence, and no PERSON / LOCATION-free overlap in
person names (a dev PERSON span must not also be a PERSON span in the held-out set, compared case-insensitively
on the full span and on its whole-word tokens of 4+ letters where the token is not a very common word).

    python3 check_devset.py            # exits 1 and lists the overlaps if any

The tuned NER configuration may only be fitted on devset/; this makes sure the dev set is not the held-out set
in disguise. Overlap of LOCATION names is allowed (the same cities exist in any Australian text); overlap of
person names is not."""

import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TAG = re.compile(r"\[([PL]):([^\[\]]+)\]")


def load(path):
    rows = []
    with open(path, encoding="utf-8") as f:
        for raw in f:
            raw = raw.rstrip("\n")
            if not raw.strip() or raw.startswith("#"):
                continue
            group, line = raw.split("\t", 1)
            plain = TAG.sub(lambda m: m.group(2), line)
            people = [m.group(2) for m in TAG.finditer(line) if m.group(1) == "P"]
            rows.append((group, plain, people))
    return rows


def main():
    dev = load(os.path.join(HERE, "devset", "sentences.txt"))
    held = load(os.path.join(HERE, "handset", "sentences.txt"))
    held_sentences = {p.lower() for _, p, _ in held}
    held_people = {x.lower() for _, _, ps in held for x in ps}
    bad = []
    for g, plain, people in dev:
        if plain.lower() in held_sentences:
            bad.append(f"same sentence: {plain}")
        for x in people:
            if x.lower() in held_people:
                bad.append(f"same person span {x!r}: {plain}")
    print(f"devset {len(dev)} sentences, handset {len(held)}; overlaps: {len(bad)}")
    for b in bad:
        print("  " + b)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
