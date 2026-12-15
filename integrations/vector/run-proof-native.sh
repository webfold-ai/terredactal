#!/bin/sh
# Proof that vector.toml in this directory redacts fixture.log through pii-svc, and fails closed,
# with Vector and pii-svc run as native processes (run-proof.sh is the same proof in containers).
#
#   1. happy path   pii-svc (bearer token) + Vector; fixture.log in; sink output diffed against
#                   expected.out. `timestamp`, `host` and `file` are replaced with placeholders first:
#                   they differ per run. Everything else is byte-for-byte what the sink wrote.
#   2. fail closed  pii-svc stopped while Vector keeps running; one more line is appended. It
#                   must reach neither the sink nor stdout, only the dead-letter file.
#   3. wrong token  fresh Vector with a token pii-svc does not know: nothing may reach the sink.
#   4. onward       the README's http sink delivers the redacted events to a loopback receiver
#                   that checks the bearer token.
#
# The only change to vector.toml is its two path prefixes: /vector/in and /vector/data (the
# container mounts of run-proof.sh) point at each run's directory. Everything else is as committed.
#
# Exit 0 only if every check passes. Needs: the Vector binary (VECTOR_BIN, or vector on PATH), the
# pii-svc binary (PII_SVC_BIN, default target/release/pii-svc; `cargo build --release -p pii-svc
# --no-default-features` builds it), curl, jq, sed, od, tr, grep, wc, sha256sum. Writes only under
# PROOF_DIR. Nothing is published beyond loopback.
#
#   PII_SVC_BIN       default ./target/release/pii-svc
#   VECTOR_BIN        default vector (on PATH)
#   PROOF_DIR         default ./.proof-native (must not exist)
#   PII_SVC_PORT      default 7780 (loopback only)

set -eu

cd "$(dirname "$0")"

PII_SVC_BIN="${PII_SVC_BIN:-./target/release/pii-svc}"
VECTOR_BIN="${VECTOR_BIN:-vector}"
PROOF_DIR="${PROOF_DIR:-./.proof-native}"
PORT="${PII_SVC_PORT:-7780}"

for t in jq sed od tr grep wc curl sha256sum "$VECTOR_BIN"; do
  command -v "$t" >/dev/null 2>&1 || { echo "missing: $t" >&2; exit 2; }
done
[ -x "$PII_SVC_BIN" ] || { echo "pii-svc binary not executable: $PII_SVC_BIN" >&2; exit 2; }
case "$PII_SVC_BIN" in /*) ;; *) PII_SVC_BIN="$PWD/$PII_SVC_BIN" ;; esac
if [ -e "$PROOF_DIR" ]; then echo "PROOF_DIR exists: $PROOF_DIR (remove it first)" >&2; exit 2; fi
case "$PROOF_DIR" in /*) ;; *) PROOF_DIR="$PWD/$PROOF_DIR" ;; esac
mkdir -p "$PROOF_DIR"
PROOF_DIR="$(cd "$PROOF_DIR" && pwd)"

PII_PID=""
VEC_PID=""
cleanup() {
  [ -n "$VEC_PID" ] && kill "$VEC_PID" 2>/dev/null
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
notfile() { [ ! -e "$1" ]; }
running() { kill -0 "$1" 2>/dev/null; }
hex() { od -An -N16 -tx1 /dev/urandom | tr -d ' \n'; }
# `file` is a placeholder too: natively it is the run directory's path, where run-proof.sh mounts /vector/in.
normalize() { jq -c '.timestamp = "<timestamp>" | .host = "<host>" | .file = "<file>"'; }
avail_mb() { awk '/MemAvailable:/{print int($2/1024)}' /proc/meminfo; }

wait_lines() { # wait_lines <run dir> <out.jsonl|data/dead-letter.log|data/received.log> <minimum lines> <timeout ms>
  _end=$(( $(now) + $4 ))
  while [ "$(now)" -lt "$_end" ]; do
    if [ -f "$1/$2" ] && [ "$(wc -l < "$1/$2")" -ge "$3" ]; then return 0; fi
    if ! running "$VEC_PID"; then echo "Vector exited early; its log:" >&2; cat "$1/vector.log" >&2; return 1; fi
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
  PII_SVC_TOKEN="$1" PII_NER=false PII_SVC_PORT="$PORT" RUST_LOG=info "$PII_SVC_BIN" > "$PROOF_DIR/pii-svc.log" 2>&1 &
  PII_PID=$!
}
stop_pii() {
  kill "$PII_PID" 2>/dev/null || true
  wait "$PII_PID" 2>/dev/null || true
  PII_PID=""
}

start_vector() { # start_vector <run dir> <token> [config file, default the run's copy of vector.toml]
  mkdir -p "$1/log" "$1/data"
  cp "$PROOF_DIR/app.log" "$1/log/app.log"
  CFG="${3:-$1/vector.toml}"
  if [ ! -f "$CFG" ]; then
    sed -e "s#/vector/in#$1/log#g" -e "s#/vector/data#$1/data#g" vector.toml > "$CFG"
  fi
  # Vector's stdout (the console sink) and stderr (its own log) land in separate files.
  PII_SVC_URL="http://127.0.0.1:$PORT" PII_SVC_TOKEN="$2" \
    "$VECTOR_BIN" --config "$CFG" > "$1/out.jsonl" 2> "$1/vector.log" &
  VEC_PID=$!
}
stop_vector() {
  kill "$VEC_PID" 2>/dev/null || true
  _end=$(( $(now) + 10000 ))
  while running "$VEC_PID" && [ "$(now)" -lt "$_end" ]; do sleep 0.1; done
  running "$VEC_PID" && kill -9 "$VEC_PID" 2>/dev/null
  wait "$VEC_PID" 2>/dev/null || true
  VEC_PID=""
}

echo "host: $(nproc) cpus, $(awk '/MemTotal:/{print int($2/1024)}' /proc/meminfo) MB RAM, $(avail_mb) MB available, load $(cut -d' ' -f1-3 /proc/loadavg)"
echo "pii-svc binary: $PII_SVC_BIN sha256:$(sha256sum "$PII_SVC_BIN" | cut -d' ' -f1)"
echo "vector  binary: $(command -v "$VECTOR_BIN") sha256:$(sha256sum "$(command -v "$VECTOR_BIN")" | cut -d' ' -f1)"
echo "vector  --version: $("$VECTOR_BIN" --version)"

# Both values are assembled here, per run, so no bearer token or key-shaped literal is ever
# committed. fixture.log carries the placeholder __RUNTIME_KEY_ID__.
TOKEN="$(hex)"
sed "s/__RUNTIME_KEY_ID__/AKIA$(hex | cut -c1-16 | tr 'a-f' 'A-F')/" fixture.log > "$PROOF_DIR/app.log"
N=$(wc -l < "$PROOF_DIR/app.log" | tr -d ' ')

echo
echo "== 1. happy path"
RUN="$PROOF_DIR/1-happy"
T0=$(now)
start_pii "$TOKEN"
wait_pii
T1=$(now)
start_vector "$RUN" "$TOKEN"
if wait_lines "$RUN" out.jsonl "$N" 60000; then
  T2=$(now)
  echo "timing: pii-svc healthy $((T1 - T0))ms after it started; $N events in the sink $((T2 - T1))ms after Vector started"
else
  echo "FAIL  fewer than $N events after 60s" >&2
  FAILURES=$((FAILURES + 1))
fi
sleep 2 # anything wrongly on its way to the sink would arrive here

echo
echo "== 2. fail closed: pii-svc stopped while Vector keeps running"
stop_pii
printf '%s\n' '2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down' >> "$RUN/log/app.log"
if wait_lines "$RUN" data/dead-letter.log 1 30000; then
  sleep 2
  OUT_N=$(wc -l < "$RUN/out.jsonl" | tr -d ' ')
  DL_N=$(wc -l < "$RUN/data/dead-letter.log" | tr -d ' ')
  check "sink output unchanged: $OUT_N lines, expected $N" test "$OUT_N" -eq "$N"
  check "appended line absent from the sink output" absent FAIL_CLOSED_SENTINEL "$RUN/out.jsonl"
  check "appended line is in the dead-letter file ($DL_N line there)" grep -q FAIL_CLOSED_SENTINEL "$RUN/data/dead-letter.log"
  check "dead-letter copy carries the drop reason" grep -q 'pii-svc call failed' "$RUN/data/dead-letter.log"
  check "Vector still running" running "$VEC_PID"
  echo "dead-letter line as written:"
  cat "$RUN/data/dead-letter.log"
else
  echo "FAIL  the appended line never reached the dead-letter file" >&2
  FAILURES=$((FAILURES + 1))
fi
stop_vector

echo
echo "== 3. wrong token: pii-svc refuses, nothing may reach the sink"
WRONG_TOKEN="not-the-token-pii-svc-knows"
start_pii "$TOKEN"
wait_pii
RUN="$PROOF_DIR/3-wrong-token"
start_vector "$RUN" "$WRONG_TOKEN"
if wait_lines "$RUN" data/dead-letter.log "$N" 60000; then
  sleep 2
  OUT_N=$(wc -l < "$RUN/out.jsonl" | tr -d ' ')
  DL_N=$(wc -l < "$RUN/data/dead-letter.log" | tr -d ' ')
  check "sink output is empty ($OUT_N lines); all $DL_N events went to the dead-letter file" test "$OUT_N" -eq 0
  check "exactly $N events in the dead-letter file" test "$DL_N" -eq "$N"
  check "dead-letter copies say the answer was not pii-svc's JSON" grep -q 'pii-svc answer was not JSON' "$RUN/data/dead-letter.log"
  check "Vector still running" running "$VEC_PID"
  echo "what pii-svc answers that token, asked directly:"
  curl -s -w '  -> HTTP %{http_code}\n' -H 'content-type: application/json' \
    -H "Authorization: Bearer $WRONG_TOKEN" -d '{"text":"x"}' "http://127.0.0.1:$PORT/redact"
else
  echo "FAIL  fewer than $N events in the dead-letter file after 60s" >&2
  FAILURES=$((FAILURES + 1))
fi
stop_vector

echo
echo "== 4. onward: the README's http sink, received by a loopback that checks the bearer token"
RUN="$PROOF_DIR/4-onward"
# A proof-only copy of vector.toml: [sinks.out] becomes the http sink block from the README's
# "Shipping onward" (with the run-time token in place of its placeholder), and a loopback
# http_server source that rejects a wrong bearer receives it into a file. The /vector/in and
# /vector/data prefixes point at this run's directory.
{
  sed -e "s#/vector/in#$RUN/log#g" -e "s#/vector/data#$RUN/data#g" vector.toml \
    | awk '/^\[sinks\.out\]/{skip=1} /^\[sinks\.dead_letter\]/{skip=0} !skip'
  cat <<EOF

[sinks.out]
type = "http"
inputs = ["redact"]
uri = "http://127.0.0.1:8686/v1/logs"
method = "post"
auth.strategy = "bearer"
auth.token = "$TOKEN"
encoding.codec = "json"
framing.method = "newline_delimited"
batch.max_events = 500
batch.max_bytes = 1000000
request.retry_initial_backoff_secs = 1
request.retry_max_duration_secs = 10
request.retry_attempts = 10

[sources.receiver]
type = "http_server"
address = "127.0.0.1:8686"
path = "/v1/logs" # strict_path is on by default: any other path is a 404
headers = ["authorization"]
auth.strategy = "bearer"
auth.token = "$TOKEN"
decoding.codec = "json"
framing.method = "newline_delimited"

[sinks.received]
type = "file"
inputs = ["receiver"]
path = "$RUN/data/received.log"
encoding.codec = "json"
EOF
} > "$PROOF_DIR/vector-onward.toml"
start_vector "$RUN" "$TOKEN" "$PROOF_DIR/vector-onward.toml"
if wait_lines "$RUN" data/received.log "$N" 60000; then
  sleep 2
  R_N=$(wc -l < "$RUN/data/received.log" | tr -d ' ')
  A_N=$(jq -r '.authorization // .Authorization // empty' "$RUN/data/received.log" | grep -cxF "Bearer $TOKEN" || true)
  check "receiver got all $N events ($R_N lines)" test "$R_N" -eq "$N"
  check "every received event carries the bearer token ($A_N of $R_N)" test "$A_N" -eq "$R_N"
  check "received messages are the redacted messages" \
    test "$(jq -r '.message' "$RUN/data/received.log" | sha256sum)" = "$(jq -r '.message' "$PROOF_DIR/1-happy/out.jsonl" | sha256sum)"
  check "nothing dead-lettered" notfile "$RUN/data/dead-letter.log"
  echo "one received event as written (token masked):"
  head -1 "$RUN/data/received.log" | jq -c 'if .authorization then .authorization = "Bearer <token>" else .Authorization = "Bearer <token>" end'
else
  echo "FAIL  fewer than $N events reached the receiver after 60s" >&2
  FAILURES=$((FAILURES + 1))
fi
stop_vector
stop_pii

echo
echo "== diff against expected.out"
if [ -f "$PROOF_DIR/1-happy/out.jsonl" ]; then normalize < "$PROOF_DIR/1-happy/out.jsonl" > "$PROOF_DIR/actual.out"; else : > "$PROOF_DIR/actual.out"; fi
if diff -u expected.out "$PROOF_DIR/actual.out" > "$PROOF_DIR/diff.txt"; then
  echo "identical: $(wc -l < "$PROOF_DIR/actual.out" | tr -d ' ') lines match expected.out"
else
  echo "DIFFERENT: see $PROOF_DIR/diff.txt" >&2
  cat "$PROOF_DIR/diff.txt" >&2
  FAILURES=$((FAILURES + 1))
fi

echo
echo "wall time: $(( $(now) - T0 ))ms; failures: $FAILURES"
echo "run artifacts: $PROOF_DIR"
[ "$FAILURES" -eq 0 ]
