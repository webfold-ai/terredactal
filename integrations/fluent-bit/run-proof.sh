#!/bin/sh
# Proof that fluent-bit.conf + pii_redact.lua in this directory redact fixture.jsonl through pii-svc,
# and fail closed. Runs Fluent Bit and pii-svc natively (no containers).
#
#   1. happy path    pii-svc (bearer token) + Fluent Bit; fixture.jsonl in; the sink output, with every
#                    record reduced to {"message": ...}, is diffed against expected.out.
#   2. fail closed   pii-svc stopped while Fluent Bit keeps running; one more line is appended. It must
#                    not appear in the sink output, and Fluent Bit must stay up.
#   3. wrong token   a fresh Fluent Bit with a token pii-svc does not know: nothing may reach the sink.
#
# Exit 0 only if every check passes. Needs: the Fluent Bit binary (FLUENT_BIT_BIN, or fluent-bit on PATH),
# the pii-svc binary (PII_SVC_BIN, default target/release/pii-svc; `cargo build --release -p pii-svc
# --no-default-features` builds it), curl, jq, sed, grep, wc. Writes only under PROOF_DIR. Nothing is
# published beyond loopback.
#
#   PII_SVC_BIN       default ./target/release/pii-svc
#   FLUENT_BIT_BIN    default fluent-bit (on PATH)
#   PROOF_DIR         default ./.proof (must not exist)
#   PII_SVC_PORT      default 7780 (loopback only)

set -eu

cd "$(dirname "$0")"

PII_SVC_BIN="${PII_SVC_BIN:-./target/release/pii-svc}"
FLUENT_BIT_BIN="${FLUENT_BIT_BIN:-fluent-bit}"
PROOF_DIR="${PROOF_DIR:-./.proof}"
PORT="${PII_SVC_PORT:-7780}"

for t in jq sed od tr grep wc curl "$FLUENT_BIT_BIN"; do
  command -v "$t" >/dev/null 2>&1 || { echo "missing: $t" >&2; exit 2; }
done
[ -x "$PII_SVC_BIN" ] || { echo "pii-svc binary not executable: $PII_SVC_BIN" >&2; exit 2; }
case "$PII_SVC_BIN" in /*) ;; *) PII_SVC_BIN="$PWD/$PII_SVC_BIN" ;; esac
if [ -e "$PROOF_DIR" ]; then echo "PROOF_DIR exists: $PROOF_DIR (remove it first)" >&2; exit 2; fi
case "$PROOF_DIR" in /*) ;; *) PROOF_DIR="$PWD/$PROOF_DIR" ;; esac
mkdir -p "$PROOF_DIR"
PROOF_DIR="$(cd "$PROOF_DIR" && pwd)"
SCRIPT_DIR="$PWD"

PII_PID=""
FB_PID=""
cleanup() {
  [ -n "$FB_PID" ] && kill "$FB_PID" 2>/dev/null
  [ -n "$PII_PID" ] && kill "$PII_PID" 2>/dev/null
  return 0
}
trap cleanup EXIT INT TERM

now() { date +%s%3N; }
FAILURES=0
check() { # check <label> <command ...>: PASS when the command exits 0
  _label=$1
  shift
  if "$@" >/dev/null 2>&1; then echo "PASS  $_label"; else echo "FAIL  $_label"; FAILURES=$((FAILURES + 1)); fi
}
absent() { ! grep -q -- "$@"; } # exits 0 when the pattern is not in the file
running() { kill -0 "$1" 2>/dev/null; }
hex() { od -An -N16 -tx1 /dev/urandom | tr -d ' \n'; }
normalize() { jq -c '{message: .message}'; }
lines() { [ -f "$1" ] && wc -l < "$1" | tr -d ' ' || echo 0; }

wait_lines() { # wait_lines <file> <minimum lines> <timeout ms>
  _end=$(( $(now) + $3 ))
  while [ "$(now)" -lt "$_end" ]; do
    if [ "$(lines "$1")" -ge "$2" ]; then return 0; fi
    if ! running "$FB_PID"; then echo "Fluent Bit exited early; its log:" >&2; cat "$1/fluent-bit.log" >&2 2>/dev/null; return 1; fi
    sleep 0.2
  done
  return 1
}

wait_pii() {
  _end=$(( $(now) + 60000 ))
  until curl -sf "http://127.0.0.1:$PORT/healthz" >/dev/null 2>&1; do
    if [ "$(now)" -ge "$_end" ]; then echo "pii-svc not healthy after 60s" >&2; return 1; fi
    sleep 0.2
  done
}

start_pii() { # start_pii <token>
  PII_NER=false PII_SVC_PORT="$PORT" PII_SVC_TOKEN="$1" RUST_LOG=info "$PII_SVC_BIN" > "$PROOF_DIR/pii-svc.log" 2>&1 &
  PII_PID=$!
}
stop_pii() {
  kill "$PII_PID" 2>/dev/null || true
  wait "$PII_PID" 2>/dev/null || true
  PII_PID=""
}

start_fb() { # start_fb <run dir> <fixture dir> <token>
  mkdir -p "$1"
  : > "$1/fluent-bit.log"
  : > "$1/lua.log"
  PII_SVC_FIXTURE_DIR="$2" PII_SVC_RUN_DIR="$1" PII_SVC_DIR="$SCRIPT_DIR" PII_REDACT_DEBUG="$1/lua.log" \
    PII_SVC_URL="http://127.0.0.1:$PORT" PII_SVC_TOKEN="$3" \
    "$FLUENT_BIT_BIN" -c "$SCRIPT_DIR/fluent-bit.conf" > "$1/fluent-bit.log" 2>&1 &
  FB_PID=$!
}
stop_fb() {
  kill "$FB_PID" 2>/dev/null || true
  wait "$FB_PID" 2>/dev/null || true
  FB_PID=""
}

echo "host: $(nproc) cpus, $(awk '/MemTotal:/{print int($2/1024)}' /proc/meminfo) MB RAM, load $(cut -d' ' -f1-3 /proc/loadavg)"
echo "fluent-bit --version: $("$FLUENT_BIT_BIN" --version 2>&1 | head -1)"
echo "pii-svc binary: $PII_SVC_BIN (sha256 $(sha256sum "$PII_SVC_BIN" | cut -c1-16)...)"
# The key-shaped value is assembled here, per run, so no bearer token or key-shaped literal is ever
# committed. fixture.jsonl carries the placeholder __RUNTIME_KEY_ID__.
TOKEN="$(hex)"
sed "s/__RUNTIME_KEY_ID__/AKIA$(hex | cut -c1-16 | tr 'a-f' 'A-F')/" fixture.jsonl > "$PROOF_DIR/app.jsonl"
mkdir -p "$PROOF_DIR/in"
mv "$PROOF_DIR/app.jsonl" "$PROOF_DIR/in/app.jsonl"
N=$(wc -l < "$PROOF_DIR/in/app.jsonl" | tr -d ' ')

echo
echo "== 1. happy path"
RUN="$PROOF_DIR/1-happy"
T0=$(now)
start_pii "$TOKEN"
wait_pii
T1=$(now)
start_fb "$RUN" "$PROOF_DIR/in" "$TOKEN"
if wait_lines "$RUN/out.jsonl" "$N" 60000; then
  sleep 2
  T2=$(now)
  echo "timing: pii-svc healthy $((T1 - T0))ms after it started; $N events in the sink $((T2 - T1))ms after Fluent Bit started"
else
  echo "FAIL  fewer than $N events in the sink after 60s" >&2
  FAILURES=$((FAILURES + 1))
  echo "the lua filter's decisions (lua.log), first lines:"; head -12 "$RUN/lua.log" 2>/dev/null
  echo "Fluent Bit's own log (tail):"; tail -12 "$RUN/fluent-bit.log" 2>/dev/null
fi

echo
echo "== 2. fail closed: pii-svc stopped while Fluent Bit keeps running"
stop_pii
printf '%s\n' '{"message":"2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down"}' >> "$PROOF_DIR/in/app.jsonl"
# Fluent Bit refreshes the file every second and curl fails fast on a refused connection; a dropped
# record leaves no trace in its log, so the check is a fixed 10 s wait and then a count.
sleep 10
OUT_N=$(lines "$RUN/out.jsonl")
check "sink output unchanged: $OUT_N lines, expected $N" test "$OUT_N" -eq "$N"
check "appended line absent from the sink output" absent FAIL_CLOSED_SENTINEL "$RUN/out.jsonl"
check "Fluent Bit still running" running "$FB_PID"
stop_fb

echo
echo "== 3. wrong token: pii-svc refuses, nothing may reach the sink"
WRONG_TOKEN="not-the-token-pii-svc-knows"
start_pii "$TOKEN"
wait_pii
echo "what pii-svc answers that token, asked directly:"
curl -s -w '  -> HTTP %{http_code}\n' -H 'content-type: application/json' \
  -H "Authorization: Bearer $WRONG_TOKEN" -d '{"text":"x"}' "http://127.0.0.1:$PORT/redact"
RUN="$PROOF_DIR/3-wrong-token"
start_fb "$RUN" "$PROOF_DIR/in" "$WRONG_TOKEN"
# Every record is dropped, so the sink stays empty: wait 20 s, then count.
sleep 20
OUT_N=$(lines "$RUN/out.jsonl")
check "sink output is empty ($OUT_N lines)" test "$OUT_N" -eq 0
check "Fluent Bit still running" running "$FB_PID"
echo "Fluent Bit log lines (tail):"
tail -5 "$RUN/fluent-bit.log"
stop_fb
stop_pii

echo
echo "== diff against expected.out"
if [ -f "$PROOF_DIR/1-happy/out.jsonl" ]; then normalize < "$PROOF_DIR/1-happy/out.jsonl" > "$PROOF_DIR/actual.out"; else : > "$PROOF_DIR/actual.out"; fi
if diff -u expected.out "$PROOF_DIR/actual.out" > "$PROOF_DIR/diff.txt"; then
  echo "identical: $(lines "$PROOF_DIR/actual.out") lines match expected.out"
else
  echo "DIFFERENT: see $PROOF_DIR/diff.txt" >&2
  cat "$PROOF_DIR/diff.txt" >&2
  FAILURES=$((FAILURES + 1))
fi

echo
echo "wall time: $(( $(now) - T0 ))ms; failures: $FAILURES"
echo "run artifacts: $PROOF_DIR"
[ "$FAILURES" -eq 0 ]
