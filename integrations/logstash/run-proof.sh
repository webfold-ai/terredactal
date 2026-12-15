#!/bin/sh
# Proof that pipeline.conf in this directory redacts fixture.log through pii-svc, and fails closed.
# Runs Logstash and pii-svc natively (no containers).
#
#   1. happy path    pii-svc (bearer token) + Logstash; fixture.log in; the output file, with every
#                    event reduced to {"message": ...}, is diffed against expected.out.
#   2. fail closed   pii-svc stopped while Logstash keeps running; one more line is appended. It must
#                    not appear in the output, must appear in the dead-letter file with the reason,
#                    and Logstash must stay up.
#   3. wrong token   a fresh Logstash with a token pii-svc does not know: nothing may reach the output;
#                    every event goes to the dead-letter file.
#
# Exit 0 only if every check passes. Needs: the Logstash home directory (LOGSTASH_HOME, or logstash on
# PATH; bin/logstash is run from the home), the pii-svc binary (PII_SVC_BIN, default
# target/release/pii-svc; `cargo build --release -p pii-svc --no-default-features` builds it), curl,
# jq, sed, od, tr, grep, wc. Writes only under PROOF_DIR. Nothing is published beyond loopback.
#
#   LOGSTASH_HOME     default: the directory of `command -v logstash` /..   (LS_HOME/bin/logstash)
#   PII_SVC_BIN       default ./target/release/pii-svc
#   PROOF_DIR         default ./.proof (must not exist)
#   PII_SVC_PORT      default 7780 (loopback only)
#   LS_JAVA_OPTS      optional; the proof sets -Xms256m -Xmx512m unless it is already set
#   LOGSTASH_USER     as root, the user Logstash runs as (default "logstash"; Logstash refuses root)

set -eu

cd "$(dirname "$0")"

PII_SVC_BIN="${PII_SVC_BIN:-./target/release/pii-svc}"
PROOF_DIR="${PROOF_DIR:-./.proof}"
PORT="${PII_SVC_PORT:-7780}"
if [ -z "${LOGSTASH_HOME:-}" ]; then
  if command -v logstash >/dev/null 2>&1; then
    LOGSTASH_HOME="$(cd "$(dirname "$(command -v logstash)")/.." && pwd)"
  else
    LOGSTASH_HOME=""
  fi
fi
LS_BIN=""
[ -n "$LOGSTASH_HOME" ] && [ -x "$LOGSTASH_HOME/bin/logstash" ] && LS_BIN="$LOGSTASH_HOME/bin/logstash"

for t in jq sed od tr grep wc curl; do
  command -v "$t" >/dev/null 2>&1 || { echo "missing: $t" >&2; exit 2; }
done
[ -n "$LS_BIN" ] || { echo "Logstash not found: set LOGSTASH_HOME to a Logstash home directory (bin/logstash inside)" >&2; exit 2; }
[ -x "$PII_SVC_BIN" ] || { echo "pii-svc binary not executable: $PII_SVC_BIN" >&2; exit 2; }
case "$PII_SVC_BIN" in /*) ;; *) PII_SVC_BIN="$PWD/$PII_SVC_BIN" ;; esac
if [ -e "$PROOF_DIR" ]; then echo "PROOF_DIR exists: $PROOF_DIR (remove it first)" >&2; exit 2; fi
case "$PROOF_DIR" in /*) ;; *) PROOF_DIR="$PWD/$PROOF_DIR" ;; esac
mkdir -p "$PROOF_DIR"
PROOF_DIR="$(cd "$PROOF_DIR" && pwd)"
# Logstash's jvm.options sets -Xms1g; a smaller -Xmx alone makes the initial heap exceed the maximum.
export LS_JAVA_OPTS="${LS_JAVA_OPTS:--Xms256m -Xmx512m}"

PII_PID=""
LS_PID=""
cleanup() {
  [ -n "$LS_PID" ] && kill "$LS_PID" 2>/dev/null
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
lines() { if [ -f "$1" ]; then wc -l < "$1" | tr -d ' '; else echo 0; fi; }

wait_lines() { # wait_lines <file> <minimum lines> <timeout ms>
  _end=$(( $(now) + $3 ))
  while [ "$(now)" -lt "$_end" ]; do
    if [ "$(lines "$1")" -ge "$2" ]; then return 0; fi
    if ! running "$LS_PID"; then echo "Logstash exited early; its log (tail):" >&2; tail -40 "$(dirname "$1")/logstash.log" >&2; return 1; fi
    sleep 0.5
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

# Logstash refuses to run as root ("Logstash cannot be run as superuser"), so as root it runs as
# LOGSTASH_USER (default "logstash", which must exist), through setpriv, with the run directory its own.
LS_USER=""
if [ "$(id -u)" = 0 ]; then
  LS_USER="${LOGSTASH_USER:-logstash}"
  id "$LS_USER" > /dev/null 2>&1 || { echo "running as root and no user $LS_USER for Logstash: create it or set LOGSTASH_USER" >&2; exit 2; }
  command -v setpriv > /dev/null 2>&1 || { echo "missing: setpriv" >&2; exit 2; }
fi

start_ls() { # start_ls <run dir> <fixture> <token>
  mkdir -p "$1"
  : > "$1/dead-letter.jsonl"
  if [ -n "$LS_USER" ]; then
    chown -R "$LS_USER" "$1"
    setpriv --reuid="$LS_USER" --regid="$LS_USER" --init-groups env \
      FIXTURE="$2" SINCE_DB="$1/sincedb" OUT="$1/out.jsonl" LS_JAVA_OPTS="$LS_JAVA_OPTS" \
      PII_SVC_URL="http://127.0.0.1:$PORT" PII_SVC_TOKEN="$3" PII_SVC_DEAD_LETTER="$1/dead-letter.jsonl" \
      "$LS_BIN" -f "$PWD/pipeline.conf" -w 1 --log.level info > "$1/logstash.log" 2>&1 &
    LS_PID=$!
    return
  fi
  FIXTURE="$2" SINCE_DB="$1/sincedb" OUT="$1/out.jsonl" \
    PII_SVC_URL="http://127.0.0.1:$PORT" PII_SVC_TOKEN="$3" PII_SVC_DEAD_LETTER="$1/dead-letter.jsonl" \
    "$LS_BIN" -f "$PWD/pipeline.conf" -w 1 --log.level info > "$1/logstash.log" 2>&1 &
  LS_PID=$!
}
stop_ls() { # Logstash flushes its outputs and exits on SIGTERM
  kill "$LS_PID" 2>/dev/null || true
  _end=$(( $(now) + 60000 ))
  while running "$LS_PID" && [ "$(now)" -lt "$_end" ]; do sleep 0.5; done
  running "$LS_PID" && kill -9 "$LS_PID" 2>/dev/null
  wait "$LS_PID" 2>/dev/null || true
  LS_PID=""
}

echo "host: $(nproc) cpus, $(awk '/MemTotal:/{print int($2/1024)}' /proc/meminfo) MB RAM, load $(cut -d' ' -f1-3 /proc/loadavg)"
echo "logstash home: $LOGSTASH_HOME ($("$LS_BIN" --version 2>/dev/null | tail -1))"
echo "pii-svc binary: $PII_SVC_BIN (sha256 $(sha256sum "$PII_SVC_BIN" | cut -c1-16)...)"
# The key-shaped value is assembled here, per run, so no bearer token or key-shaped literal is ever
# committed. fixture.log carries the placeholder __RUNTIME_KEY_ID__.
TOKEN="$(hex)"
sed "s/__RUNTIME_KEY_ID__/AKIA$(hex | cut -c1-16 | tr 'a-f' 'A-F')/" fixture.log > "$PROOF_DIR/app.log"
if [ -n "$LS_USER" ]; then chown -R "$LS_USER" "$PROOF_DIR"; chmod -R a+rX "$PROOF_DIR"; fi
N=$(wc -l < "$PROOF_DIR/app.log" | tr -d ' ')

echo
echo "== 1. happy path"
RUN="$PROOF_DIR/1-happy"
T0=$(now)
start_pii "$TOKEN"
wait_pii
T1=$(now)
start_ls "$RUN" "$PROOF_DIR/app.log" "$TOKEN"
if wait_lines "$RUN/out.jsonl" "$N" 120000; then
  T2=$(now)
  echo "timing: pii-svc healthy $((T1 - T0))ms after it started; $N events in the output file $((T2 - T1))ms after Logstash started (JVM start-up included)"
else
  echo "FAIL  fewer than $N events in the output file after 120s" >&2
  FAILURES=$((FAILURES + 1))
fi

echo
echo "== 2. fail closed: pii-svc stopped while Logstash keeps running"
stop_pii
printf '%s\n' '2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down' >> "$PROOF_DIR/app.log"
if wait_lines "$RUN/dead-letter.jsonl" 1 60000; then
  sleep 2
  OUT_N=$(lines "$RUN/out.jsonl")
  DL_N=$(lines "$RUN/dead-letter.jsonl")
  check "output unchanged: $OUT_N lines, expected $N" test "$OUT_N" -eq "$N"
  check "appended line absent from the output" absent FAIL_CLOSED_SENTINEL "$RUN/out.jsonl"
  check "appended line is in the dead-letter file ($DL_N line there)" grep -q FAIL_CLOSED_SENTINEL "$RUN/dead-letter.jsonl"
  check "dead-letter copy carries the reason" grep -q '"error"' "$RUN/dead-letter.jsonl"
  check "Logstash still running" running "$LS_PID"
  echo "dead-letter line as written (the message is the unredacted event; keep that file where the original log lives):"
  cat "$RUN/dead-letter.jsonl"
else
  echo "FAIL  the appended line never reached the dead-letter file" >&2
  FAILURES=$((FAILURES + 1))
fi
stop_ls

echo
echo "== 3. wrong token: pii-svc refuses, nothing may reach the output"
WRONG_TOKEN="not-the-token-pii-svc-knows"
start_pii "$TOKEN"
wait_pii
RUN="$PROOF_DIR/3-wrong-token"
start_ls "$RUN" "$PROOF_DIR/app.log" "$WRONG_TOKEN"
if wait_lines "$RUN/dead-letter.jsonl" "$N" 120000; then
  sleep 2
  OUT_N=$(lines "$RUN/out.jsonl")
  DL_N=$(lines "$RUN/dead-letter.jsonl")
  check "output file has $OUT_N lines (expected 0)" test "$OUT_N" -eq 0
  check "exactly $N events in the dead-letter file ($DL_N)" test "$DL_N" -eq "$N"
  check "dead-letter copies say pii-svc refused the token" grep -q 'HTTP 401' "$RUN/dead-letter.jsonl"
  check "Logstash still running" running "$LS_PID"
  echo "what pii-svc answers that token, asked directly:"
  curl -s -w '  -> HTTP %{http_code}\n' -H 'content-type: application/json' \
    -H "Authorization: Bearer $WRONG_TOKEN" -d '{"text":"x"}' "http://127.0.0.1:$PORT/redact"
  echo "one dead-letter line as written:"
  head -1 "$RUN/dead-letter.jsonl"
else
  echo "FAIL  fewer than $N events in the dead-letter file after 120s" >&2
  FAILURES=$((FAILURES + 1))
fi
stop_ls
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
