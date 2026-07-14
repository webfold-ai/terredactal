#!/usr/bin/env python3
"""Track B — secret-scanning benchmark.

Compares the three directory secret-scanners head to head:
  * `pii-svc scan`   (this project's CLI; deterministic secrets pass)
  * trufflehog       (filesystem mode, verification off for shape-only parity)
  * rusty-hog        (duroc_hog filesystem scanner; regex ruleset, +/- entropy)

The PII corpus is packed into a directory of multi-line files (one document per
line) so the scanners — which report file + line — can be scored at LINE
granularity against the planted CREDENTIAL spans (API keys, AWS keys, JWTs).

Measures, per scanner: end-to-end wall-clock (median of N trials), peak resident
memory (polled from /proc/<pid>/status VmHWM), and credential recall/precision.
"""

from __future__ import annotations

import json
import shutil
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

HERE = Path(__file__).parent
CORPUS = HERE / "corpus" / "corpus.jsonl"
GOLD = HERE / "corpus" / "gold.jsonl"
WORK = HERE / "results" / "scan_work"
TRIALS = 7
DOCS_PER_FILE = 20
BIG_REPLICAS = 20  # for steady-state throughput

CREDENTIAL_TYPES = {"API_KEY", "AWS_KEY", "JWT"}

# Filled in once the binaries are located.
TRUFFLEHOG = Path("/tmp/bench-build/bin/trufflehog")
DUROC = Path("/tmp/bench-competitors/rusty-hog/target/release/duroc_hog")
PIISVC = Path("/home/user/pii-svc/target/release/pii-svc")


def load_docs():
    docs = [json.loads(l) for l in CORPUS.open() if l.strip()]
    gold = {g["id"]: g["spans"] for g in (json.loads(l) for l in GOLD.open() if l.strip())}
    return docs, gold


def pack_corpus(docs, gold, dest: Path, replicas: int = 1):
    """Write docs into files of DOCS_PER_FILE lines. Return (cred_lines, total_bytes,
    n_files, n_lines) where cred_lines is the set of (relpath, lineno) carrying a
    planted credential (lineno is 1-based)."""
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    cred_lines = set()
    total_bytes = 0
    n_files = 0
    n_lines = 0
    seq = []
    for r in range(replicas):
        for d in docs:
            seq.append(d)
    fi = 0
    for start in range(0, len(seq), DOCS_PER_FILE):
        chunk = seq[start:start + DOCS_PER_FILE]
        rel = f"file_{fi:05d}.txt"
        lines = []
        for li, d in enumerate(chunk, start=1):
            lines.append(d["text"])
            has_cred = any(s["type"] in CREDENTIAL_TYPES for s in gold[d["id"]])
            if has_cred:
                cred_lines.add((rel, li))
            n_lines += 1
        body = "\n".join(lines) + "\n"
        (dest / rel).write_text(body)
        total_bytes += len(body.encode())
        n_files += 1
        fi += 1
    return cred_lines, total_bytes, n_files, n_lines


def run_with_rss(argv, **kw):
    """Run argv; return (wall_seconds, peak_rss_kb, completed_process). Peak RSS is
    polled from /proc/<pid>/status VmHWM (monotonic high-water mark)."""
    peak = {"kb": 0}
    t0 = time.perf_counter()
    proc = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                            text=True, **kw)

    def poll():
        status = Path(f"/proc/{proc.pid}/status")
        while proc.poll() is None:
            try:
                for line in status.read_text().splitlines():
                    if line.startswith("VmHWM:"):
                        peak["kb"] = max(peak["kb"], int(line.split()[1]))
                        break
            except (OSError, ValueError):
                pass
            time.sleep(0.002)

    th = threading.Thread(target=poll)
    th.start()
    out, err = proc.communicate()
    th.join()
    wall = time.perf_counter() - t0
    proc.stdout_data, proc.stderr_data = out, err
    return wall, peak["kb"], proc


# ---- per-scanner invocation + output parsing -> set of (relpath, lineno) ----

# pii-svc raw entity types that are credentials/secrets (its trufflehog-class pass)
PIISVC_CRED = {"API_KEY", "JWT", "SECRET", "PRIVATE_KEY"}


def parse_piisvc(scan_dir: Path, proc) -> set:
    found = set()
    for line in proc.stdout_data.splitlines():
        # "path:line<ws>ENTITY_TYPE<ws>[SECRET]?"
        parts = line.split("\t") if "\t" in line else line.split()
        if len(parts) < 2:
            continue
        loc, etype = parts[0], parts[1]
        if etype not in PIISVC_CRED or ":" not in loc:
            continue
        path, _, ln = loc.rpartition(":")
        try:
            found.add((Path(path).name, int(ln)))
        except ValueError:
            pass
    return found


def parse_trufflehog(scan_dir: Path, proc) -> set:
    found = set()
    for line in proc.stdout_data.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        try:
            obj = json.loads(line)
        except json.JSONDecodeError:
            continue
        meta = (obj.get("SourceMetadata") or {}).get("Data") or {}
        fs = meta.get("Filesystem") or {}
        f = fs.get("file")
        ln = fs.get("line")
        if f is not None and ln is not None:
            found.add((Path(f).name, int(ln)))  # trufflehog filesystem line is 1-based
    return found


# rusty-hog's ruleset also carries PII patterns; exclude the non-credential ones
# so Track B scores the *secret* task all three tools are designed for.
DUROC_NON_CRED = {
    "Email address", "Phone number", "Social Security Number",
    "Credit Card Number", "Credit card number", "IP Address (IPv4)",
    "IP Address (IPv6)", "URL", "Date of Birth",
}


def parse_duroc(scan_dir: Path, proc, outfile: Path) -> set:
    found = set()
    try:
        data = json.loads(outfile.read_text())
    except (OSError, json.JSONDecodeError):
        return found
    for item in data:
        if item.get("reason") in DUROC_NON_CRED:
            continue
        path = item.get("path") or item.get("file")
        ln = item.get("linenum") or item.get("line_num") or item.get("line")
        if path is not None and ln is not None:
            found.add((Path(path).name, int(ln)))
    return found


def bench_scanner(name, make_argv, parse, scan_dir, trials, outfile=None):
    walls, rss = [], []
    last_proc = None
    for _ in range(trials):
        if outfile and outfile.exists():
            outfile.unlink()
        argv = make_argv(scan_dir, outfile)
        wall, peak_kb, proc = run_with_rss(argv)
        walls.append(wall)
        rss.append(peak_kb)
        last_proc = proc
    found = parse(scan_dir, last_proc, outfile) if outfile else parse(scan_dir, last_proc)
    return {
        "wall_s": statistics.median(walls),
        "wall_best": min(walls),
        "peak_rss_mb": round(statistics.median(rss) / 1024.0, 1),
        "found": found,
    }


def score(found: set, cred_lines: set):
    tp = len(found & cred_lines)
    fp = len(found - cred_lines)
    fn = len(cred_lines - found)
    recall = tp / (tp + fn) if (tp + fn) else None
    precision = tp / (tp + fp) if (tp + fp) else None
    return {"tp": tp, "fp": fp, "fn": fn, "recall": recall, "precision": precision}


def fmt(x):
    return " — " if x is None else f"{x:.3f}"


def main() -> None:
    debug = "--debug" in sys.argv
    docs, gold = load_docs()

    small = WORK / "small"
    cred_lines, sbytes, sfiles, slines = pack_corpus(docs, gold, small, replicas=1)
    big = WORK / "big"
    _, bbytes, bfiles, blines = pack_corpus(docs, gold, big, replicas=BIG_REPLICAS)
    print(f"small corpus: {sfiles} files, {slines} lines, {sbytes} bytes, "
          f"{len(cred_lines)} credential-bearing lines", file=sys.stderr)

    scanners = []
    if PIISVC.exists():
        scanners.append((
            "pii-svc scan", PIISVC,
            lambda d, o: [str(PIISVC), "scan", str(d)],
            parse_piisvc, None,
        ))
    if TRUFFLEHOG.exists():
        scanners.append((
            "trufflehog", TRUFFLEHOG,
            lambda d, o: [str(TRUFFLEHOG), "filesystem", str(d),
                          "--json", "--no-verification", "--no-update"],
            parse_trufflehog, None,
        ))
    if DUROC.exists():
        out = WORK / "duroc_out.json"
        scanners.append((
            "rusty-hog (duroc)", DUROC,
            lambda d, o: [str(DUROC), "--entropy", "-o", str(o), str(d)],
            parse_duroc, out,
        ))

    if debug:
        for name, _bin, mk, _p, of in scanners:
            if of and of.exists():
                of.unlink()
            wall, _rss, proc = run_with_rss(mk(small, of))
            print(f"\n===== {name} raw (first 600 chars stdout) =====")
            print(proc.stdout_data[:600])
            print(f"----- stderr (first 300) -----\n{proc.stderr_data[:300]}")
            if of and of.exists():
                print(f"----- {of.name} (first 400) -----\n{of.read_text()[:400]}")
        return

    results = {}
    for name, _bin, mk, parse, of in scanners:
        r = bench_scanner(name, mk, parse, small, TRIALS, of)
        # steady-state throughput from the big corpus (single timed pass set)
        rb = bench_scanner(name, mk, parse, big, max(3, TRIALS // 2), of)
        r["mb_per_s_big"] = round((bbytes / 1_048_576) / rb["wall_s"], 2) if rb["wall_s"] else None
        r["score"] = score(r["found"], cred_lines)
        results[name] = r

    summary = {n: {k: v for k, v in r.items() if k != "found"} for n, r in results.items()}
    summary["_meta"] = {"small_bytes": sbytes, "small_files": sfiles,
                        "credential_lines": len(cred_lines), "big_bytes": bbytes}
    (HERE / "results" / "scan.json").write_text(json.dumps(summary, indent=2, default=str))

    print("\n## Secret scanning — pii-svc scan vs trufflehog vs rusty-hog\n")
    print(f"_Corpus: {sfiles} files / {slines} lines / {sbytes/1024:.0f} KB, "
          f"{len(cred_lines)} lines carry a planted credential._\n")
    print("| scanner | scan time (ms) | steady MB/s | peak RSS (MB) | recall | precision | TP | FP | FN |")
    print("|---|---|---|---|---|---|---|---|---|")
    for name, _b, _m, _p, _o in scanners:
        r = results[name]
        s = r["score"]
        print(f"| {name} | {r['wall_s']*1000:.0f} | {fmt(r['mb_per_s_big'])} | {r['peak_rss_mb']:.1f} "
              f"| {fmt(s['recall'])} | {fmt(s['precision'])} | {s['tp']} | {s['fp']} | {s['fn']} |")


if __name__ == "__main__":
    main()
