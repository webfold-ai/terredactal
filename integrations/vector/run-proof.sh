#!/bin/sh
# Proof that vector.toml in this directory redacts fixture.log through pii-svc, and fails closed.
#
#   1. happy path   pii-svc (bearer token) + Vector; fixture.log in; sink output diffed against
#                   expected.out. `timestamp` and `host` are replaced with placeholders first:
#                   they differ per run. Everything else is byte-for-byte what the sink wrote.
#   2. fail closed  pii-svc stopped while Vector keeps running; one more line is appended. It
#                   must reach neither the sink nor stdout, only the dead-letter file.
#   3. wrong token  fresh Vector with a token pii-svc does not know: nothing may reach the sink.
#
# Exit 0 only if every check passes. Needs docker, jq, sed, od, tr, grep, wc. Writes only under
# PROOF_DIR. Nothing is published to a host port; the two containers talk on a private network.
#
#   PII_SVC_IMAGE  default docker.io/webfold/terredactal:v0.1.1. If that is not pullable yet,
#                  build it from the repo root: docker build -t docker.io/webfold/terredactal:v0.1.1 .
#   VECTOR_IMAGE   default timberio/vector at the digest recorded in README.md (0.63.0-debian)
#   PROOF_DIR      default ./.proof (must not exist)

set -eu

cd "$(dirname "$0")"

PII_SVC_IMAGE="${PII_SVC_IMAGE:-docker.io/webfold/terredactal:v0.1.1}"
VECTOR_IMAGE="${VECTOR_IMAGE:-timberio/vector@sha256:66a72f7c2ba5e0a8a188cf8d5ea50eb7f9802b24150190fed33e577eb60bba54}" # 0.63.0-debian
PROOF_DIR="${PROOF_DIR:-./.proof}"

for t in docker jq sed od tr grep wc; do
  command -v "$t" >/dev/null 2>&1 || { echo "missing: $t" >&2; exit 2; }
done
if [ -e "$PROOF_DIR" ]; then echo "PROOF_DIR exists: $PROOF_DIR (remove it first)" >&2; exit 2; fi
case "$PROOF_DIR" in /*) ;; *) PROOF_DIR="$PWD/$PROOF_DIR" ;; esac
mkdir -p "$PROOF_DIR"
PROOF_DIR="$(cd "$PROOF_DIR" && pwd)"

NET="proof-net-$$"
PII="proof-pii-$$"
VEC="proof-vector-$$"
UID_GID="$(id -u):$(id -g)"
CLI_PID=""
cleanup() {
  docker rm -f "$VEC" "$PII" >/dev/null 2>&1 || true
  docker network rm "$NET" >/dev/null 2>&1 || true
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
running() { [ "$(docker inspect -f '{{.State.Running}}' "$1")" = true ]; }
hex() { od -An -N16 -tx1 /dev/urandom | tr -d ' \n'; }
normalize() { jq -c '.timestamp = "<timestamp>" | .host = "<host>"'; }
avail_mb() { awk '/MemAvailable:/{print int($2/1024)}' /proc/meminfo; }

wait_lines() { # wait_lines <run dir> <out|data/dead-letter.log> <minimum lines> <timeout ms>
  _end=$(( $(now) + $4 ))
  while [ "$(now)" -lt "$_end" ]; do
    if [ -f "$1/$2" ] && [ "$(wc -l < "$1/$2")" -ge "$3" ]; then return 0; fi
    if ! kill -0 "$CLI_PID" 2>/dev/null; then echo "Vector exited early; its log:" >&2; cat "$1/vector.log" >&2; return 1; fi
    sleep 0.2
  done
  return 1
}

wait_pii() {
  _end=$(( $(now) + 60000 ))
  until docker exec "$PII" curl -sf http://127.0.0.1:7780/healthz >/dev/null 2>&1; do
    if [ "$(now)" -ge "$_end" ]; then echo "pii-svc not healthy after 60s" >&2; return 1; fi
    sleep 0.2
  done
}

start_vector() { # start_vector <run dir> <token> [config file, default ./vector.toml]
  mkdir -p "$1/log" "$1/data"
  cp "$PROOF_DIR/app.log" "$1/log/app.log"
  CFG="${3:-$PWD/vector.toml}"
  # The docker client runs in the foreground (backgrounded by the shell) so that the container's
  # stdout, i.e. the console sink, and stderr, i.e. Vector's own log, land in separate files.
  docker run --name "$VEC" --network "$NET" --user "$UID_GID" \
    -e PII_SVC_URL="http://$PII:7780" -e PII_SVC_TOKEN="$2" \
    -v "$CFG:/vector/vector.toml:ro" \
    -v "$1/log:/vector/in" -v "$1/data:/vector/data" \
    "$VECTOR_IMAGE" --config /vector/vector.toml > "$1/out.jsonl" 2> "$1/vector.log" &
  CLI_PID=$!
}

stop_vector() {
  docker stop -t 5 "$VEC" >/dev/null 2>&1 || true
  wait "$CLI_PID" 2>/dev/null || true
  docker rm -f "$VEC" >/dev/null 2>&1 || true
}

for img in "$PII_SVC_IMAGE" "$VECTOR_IMAGE"; do
  docker image inspect "$img" >/dev/null 2>&1 || docker pull "$img"
done
echo "box: $(nproc) cpus, $(awk '/MemTotal:/{print int($2/1024)}' /proc/meminfo) MB RAM, $(avail_mb) MB available, load $(cut -d' ' -f1-3 /proc/loadavg)"
echo "pii-svc image: $(docker image inspect --format '{{index .RepoDigests 0}}' "$PII_SVC_IMAGE")"
echo "vector  image: $(docker image inspect --format '{{index .RepoDigests 0}}' "$VECTOR_IMAGE")"
echo "vector  --version: $(docker run --rm "$VECTOR_IMAGE" --version)"

# Both values are assembled here, per run, so no bearer token or key-shaped literal is ever
# committed. fixture.log carries the placeholder __RUNTIME_KEY_ID__.
TOKEN="$(hex)"
RUNTIME_KEY="AKIA$(hex | cut -c1-16 | tr 'a-f' 'A-F')"
sed "s/__RUNTIME_KEY_ID__/$RUNTIME_KEY/" fixture.log > "$PROOF_DIR/app.log"
N=$(wc -l < "$PROOF_DIR/app.log" | tr -d ' ')

docker network create "$NET" >/dev/null

echo
echo "== 1. happy path"
RUN="$PROOF_DIR/1-happy"
T0=$(now)
docker run -d --name "$PII" --network "$NET" \
  -e PII_SVC_TOKEN="$TOKEN" -e PII_NER=false "$PII_SVC_IMAGE" >/dev/null
wait_pii
T1=$(now)
start_vector "$RUN" "$TOKEN"
if wait_lines "$RUN" out.jsonl "$N" 60000; then
  T2=$(now)
  echo "timing: pii-svc healthy $((T1 - T0))ms after its container started; $N events in the sink $((T2 - T1))ms after the Vector container started"
else
  echo "FAIL  drain: fewer than $N events after 60s" >&2
  FAILURES=$((FAILURES + 1))
fi
sleep 2 # anything wrongly on its way to the sink would arrive here

echo
echo "== 2. fail closed: pii-svc stopped while Vector keeps running"
docker stop -t 2 "$PII" >/dev/null
echo '2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down' >> "$RUN/log/app.log"
if wait_lines "$RUN" data/dead-letter.log 1 30000; then
  sleep 2
  OUT_N=$(wc -l < "$RUN/out.jsonl" | tr -d ' ')
  DL_N=$(wc -l < "$RUN/data/dead-letter.log" | tr -d ' ')
  check "sink output unchanged: $OUT_N lines, expected $N" test "$OUT_N" -eq "$N"
  check "appended line absent from the sink output" absent FAIL_CLOSED_SENTINEL "$RUN/out.jsonl"
  check "appended line is in the dead-letter file ($DL_N line there)" grep -q FAIL_CLOSED_SENTINEL "$RUN/data/dead-letter.log"
  check "dead-letter copy carries the drop reason" grep -q 'pii-svc call failed' "$RUN/data/dead-letter.log"
  check "Vector still running" running "$VEC"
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
docker start "$PII" >/dev/null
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
  check "Vector still running" running "$VEC"
  echo "what pii-svc answers that token, asked directly:"
  docker exec "$PII" curl -s -w '  -> HTTP %{http_code}\n' -H 'content-type: application/json' \
    -H "Authorization: Bearer $WRONG_TOKEN" -d '{"text":"x"}' http://127.0.0.1:7780/redact
else
  echo "FAIL  fewer than $N events in the dead-letter file after 60s" >&2
  FAILURES=$((FAILURES + 1))
fi
stop_vector

echo
echo "== 4. onward: the README's http sink, received by a loopback that checks the bearer token"
RUN="$PROOF_DIR/4-onward"
mkdir -p "$RUN/log" "$RUN/data"
cp "$PROOF_DIR/app.log" "$RUN/log/app.log"
# A proof-only copy of vector.toml: [sinks.out] becomes the http sink block from the README's
# "Shipping onward" (with the run-time token in place of its placeholder), and a loopback
# http_server source that rejects a wrong bearer receives it into a file.
awk '/^\[sinks\.out\]/{skip=1} /^\[sinks\.dead_letter\]/{skip=0} !skip' vector.toml > "$RUN/vector.toml"
cat >> "$RUN/vector.toml" <<EOF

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
path = "/vector/data/received.log"
encoding.codec = "json"
EOF
start_vector "$RUN" "$TOKEN" "$RUN/vector.toml"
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

echo
echo "== diff against expected.out"
normalize < "$PROOF_DIR/1-happy/out.jsonl" > "$PROOF_DIR/actual.out"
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
