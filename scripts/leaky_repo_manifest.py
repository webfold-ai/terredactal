#!/usr/bin/env python3
"""Build (or check) the leaky-repo expectation manifest for pii-core's adversarial corpus test.

The vendored corpus (crates/pii-core/tests/fixtures/leaky-repo/) is aquasecurity/leaky-repo at a
pinned commit: a public MIT test repository of deliberately non-functional, planted secrets.

This script never prints a secret value. For every corpus class it finds the planted literal with
an INDEPENDENT pattern (not the scanner's own recognizer), and records only:

    class   entity   file   start   end   sha256(literal)

so the test can assert the scanner detects the same class at the same byte span, and that the
bytes at that span are the ones this manifest pinned, without the repository ever carrying the
literal in a machine-readable expectation file.

Usage: python3 scripts/leaky_repo_manifest.py [--write|--check]
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CORPUS = ROOT / "crates/pii-core/tests/fixtures/leaky-repo"
MANIFEST = ROOT / "crates/pii-core/tests/fixtures/leaky-repo.manifest.tsv"
UPSTREAM_SHA = "75fb8f059b1a729174e2fdcf4b09af9dd3aa98bb"
MAX_ROWS_PER_CLASS = 3


class Class:
    def __init__(self, name: str, entity: str, pattern: str, group: int = 0) -> None:
        self.name = name
        self.entity = entity
        self.pattern = pattern
        self.group = group


CLASSES = [
    Class("aws-access-key", "API_KEY", r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"),
    Class("github-token", "API_KEY", r"\b(?:gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,})\b"),
    Class("slack-token", "API_KEY", r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b"),
    Class("stripe-key", "API_KEY", r"\b(?:sk|pk|rk)_(?:live|test)_[A-Za-z0-9]{20,}\b"),
    Class("google-api-key", "API_KEY", r"\bAIza[0-9A-Za-z\-_]{20,}\b"),
    Class("jwt", "JWT", r"\beyJ[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\.[A-Za-z0-9_-]{8,}\b"),
    Class(
        "database-url-password",
        "SECRET",
        r"\b(?:postgres|postgresql|mysql|mongodb|redis)://[^:\s/@]+:([^@\s/]{3,})@",
        group=1,
    ),
    Class(
        "password-assignment",
        "SECRET",
        r"(?i)\b(?:password|passwd|pwd|secret|token|api_key|apikey|client_secret)\s*[:=]\s*[\"']?([^\s\"'<>]{6,})",
        group=1,
    ),
]


def private_key_spans(data: bytes) -> list[tuple[int, int]]:
    """Whole PEM private-key block, the same contract as the scanner: BEGIN line .. END dashes."""
    out = []
    needle = b"-----BEGIN "
    at = 0
    while True:
        begin = data.find(needle, at)
        if begin < 0:
            return out
        label_end = data.find(b"-----", begin + len(needle))
        if label_end < 0:
            return out
        label = data[begin + len(needle) : label_end]
        if not label.endswith(b"PRIVATE KEY"):
            at = label_end + 5
            continue
        end = data.find(b"-----END ", label_end)
        if end < 0:
            return out
        dashes = data.find(b"-----", end + 9)
        if dashes < 0:
            return out
        e = dashes + 5
        out.append((begin, e))
        at = e


def upstream_sums() -> dict[str, str]:
    """logical upstream path -> sha256 of the decoded bytes (the vendored pin)."""
    out: dict[str, str] = {}
    path = CORPUS / "SHA256SUMS"
    for line in path.read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        digest, rel = line.split(None, 1)
        out[rel.strip()] = digest
    return out


def corpus_bytes(rel: str, expected: str) -> bytes:
    """Decode encoded/<rel>.hex and refuse it unless it is the pinned upstream file."""
    text = (CORPUS / "encoded" / (rel + ".hex")).read_text()
    data = bytes.fromhex("".join(text.split()))
    got = hashlib.sha256(data).hexdigest()
    assert got == expected, f"{rel}: decoded {got}, pinned {expected}"
    return data


def collect() -> list[tuple[str, str, str, int, int, str]]:
    rows: list[tuple[str, str, str, int, int, str]] = []
    sums = upstream_sums()
    for cls in CLASSES:
        import re

        rx = re.compile(cls.pattern)
        hits: list[tuple[str, int, int]] = []
        for rel, expected in sorted(sums.items()):
            if rel.startswith(".leaky-meta/") or rel == "README.md":
                continue
            data = corpus_bytes(rel, expected)
            try:
                text = data.decode("utf-8")
            except UnicodeDecodeError:
                continue
            for m in rx.finditer(text):
                s, e = m.span(cls.group)
                if s < e:
                    hits.append((rel, len(text[:s].encode()), len(text[:e].encode())))
        for rel, s, e in hits[:MAX_ROWS_PER_CLASS]:
            literal = corpus_bytes(rel, sums[rel])[s:e]
            digest = hashlib.sha256(literal).hexdigest()
            rows.append((cls.name, cls.entity, rel, s, e, digest))
    for rel, expected in sorted(sums.items()):
        if rel.startswith(".leaky-meta/") or rel == "README.md":
            continue
        data = corpus_bytes(rel, expected)
        for s, e in private_key_spans(data)[:MAX_ROWS_PER_CLASS]:
            digest = hashlib.sha256(data[s:e]).hexdigest()
            rows.append(("private-key", "PRIVATE_KEY", rel, s, e, digest))
    rows.sort(key=lambda r: (r[0], r[2], r[3]))
    return rows


HEADER = (
    "# leaky-repo expectation manifest - generated by scripts/leaky_repo_manifest.py\n"
    f"# upstream: aquasecurity/leaky-repo @ {UPSTREAM_SHA} (MIT, Copyright 2019 Dylan Katz)\n"
    "# class\tentity\tfile\tstart\tend\tsha256 of the bytes at [start,end)\n"
)


def render(rows: list[tuple[str, str, str, int, int, str]]) -> str:
    return HEADER + "".join("\t".join(map(str, r)) + "\n" for r in rows)


def main() -> int:
    rows = collect()
    text = render(rows)
    if "--check" in sys.argv:
        if not MANIFEST.exists() or MANIFEST.read_text() != text:
            print("manifest is stale: rerun with --write", file=sys.stderr)
            return 1
        print(f"manifest ok: {len(rows)} rows")
        return 0
    MANIFEST.write_text(text)
    per: dict[str, int] = {}
    for r in rows:
        per[r[0]] = per.get(r[0], 0) + 1
    print(f"wrote {MANIFEST.relative_to(ROOT)}: {len(rows)} rows {per}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
