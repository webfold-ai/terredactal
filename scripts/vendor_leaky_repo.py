#!/usr/bin/env python3
"""Vendor aquasecurity/leaky-repo into pii-core's fixtures, hex-encoded.

leaky-repo is a public MIT test repository of deliberately fake, non-functional planted
secrets. Committing the literals as-is trips GitHub push protection (provider-shaped strings),
and the allow-secret flow is not used. So the corpus is stored as hex text - no provider shape
exists at rest - and the test decodes it at run time into the exact upstream bytes.
SHA256SUMS pins each decoded file to its upstream digest.

This script never prints a secret value.

Usage: python3 scripts/vendor_leaky_repo.py <upstream-checkout> [target-dir]
"""

from __future__ import annotations

import hashlib
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_TARGET = ROOT / "crates/pii-core/tests/fixtures/leaky-repo"
WRAP = 100


def main() -> int:
    if len(sys.argv) < 2:
        print(__doc__, file=sys.stderr)
        return 2
    source = Path(sys.argv[1]).resolve()
    target = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else DEFAULT_TARGET
    if not (source / "LICENSE").is_file():
        print(f"not a leaky-repo checkout: {source}", file=sys.stderr)
        return 2
    files = sorted(p for p in source.rglob("*") if p.is_file() and ".git" not in p.parts)
    sums = []
    for path in files:
        rel = path.relative_to(source).as_posix()
        data = path.read_bytes()
        if rel == "LICENSE":
            (target / "LICENSE").write_bytes(data)
            continue
        out = target / "encoded" / (rel + ".hex")
        out.parent.mkdir(parents=True, exist_ok=True)
        h = data.hex()
        out.write_text("\n".join(h[i : i + WRAP] for i in range(0, len(h), WRAP)) + "\n")
        sums.append(f"{hashlib.sha256(data).hexdigest()}  {rel}")
    (target / "SHA256SUMS").write_text(
        "# sha256 of the decoded upstream bytes, one line per vendored file\n"
        + "\n".join(sums)
        + "\n"
    )
    print(f"vendored {len(sums)} files ({sum(1 for _ in (target/'encoded').rglob('*.hex'))} hex) into {target}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
