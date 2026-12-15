# Vector → pii-svc

A Vector configuration that redacts every log event's `message` through `pii-svc` before the
event is shipped, and the script that proves it does what it says.

**Tested with:** Vector 0.63.0 (`timberio/vector:0.63.0-debian`, digest below) against the
`pii-svc` image built from this repository's `Dockerfile` (tag `v0.2.0` where the proof ran,
now also `v0.1.1`; digest below), running its regex and checksum passes only (`PII_NER=false`). Not tested with
any other Vector version, source, transform or sink.

This is not a Vector plugin and there is nothing to compile. Vector's way to "call an HTTP
service and use the answer" is a `remap` transform; this directory is that transform, two
sinks, and a proof.

## What it does

```text
sources.app (file) ─▶ transforms.redact (remap) ─▶ sinks.out (console; put your shipper sink here)
                              │
                              └─ dropped on any failure ─▶ sinks.dead_letter (file, unredacted)
```

For each event, `transforms.redact`:

1. takes `.message`. An event with no string `message` is dropped.
2. sends `POST $PII_SVC_URL/redact` with body `{"text": <message>}` and
   `Authorization: Bearer $PII_SVC_TOKEN` only when `PII_SVC_TOKEN` is set and non-empty.
3. on an answer that has `pii-svc`'s `RedactResponse` shape, replaces `.message` with its
   `redacted_text`. It changes nothing else: `timestamp`, `host`, `source_type`, `file` and
   any parsed fields pass as they were.
4. on anything else, removes the event from the stream to `out` and writes a copy, with the
   reason attached, to the dead-letter file ([Failure mode](#failure-mode-fail-closed)).

On `fixture.log`, step 3 turns nine lines into the nine lines of [`expected.out`](expected.out):
the TFN, ABN and Medicare numbers become `[AU_TFN]`, `[AU_ABN]`, `[AU_MEDICARE]`; the
address becomes `[EMAIL_ADDRESS]`; the assembled key-shaped value becomes `[API_KEY]`; the
Visa test card number becomes `[CREDIT_CARD]`. Two nine-digit numbers that fail the TFN
checksum stay as they are. `timestamp` and `host` are the only fields that differ between runs.

## The wire

From [`openapi.yaml`](../../openapi.yaml), and as answered by the image above:

| request | response |
|---|---|
| `GET /healthz` | `200 ok`. Liveness only: it says nothing about which detection passes loaded |
| `POST /redact` `{"text": "..."}` with the right bearer | `200 {"redacted_text": "...", "findings": [...]}` |
| same, body with an unknown field, `null` text, or not JSON | `400` |
| same, bearer missing or wrong while the server has `PII_SVC_TOKEN` | `401 unauthorized` (plain text) |

**It is per-event only.** `RedactRequest` has one `text` field and `additionalProperties:
false`; there is no array or batch form. The transform makes one HTTP request per event and
there is no batch size to tune on the redaction call. Whatever `batch.*` settings the
downstream sink has size the batch of *already-redacted* events going onward; they do not
touch `pii-svc`.

## Failure mode: fail closed

Vector's default is the wrong one for a redaction step. The `remap` transform's
`drop_on_error` is `false` by default, and its documentation says what that means: *"if a VRL
program encounters an error when processing an event, the original, unmodified event is sent
downstream."* Here "unmodified" is "unredacted".

`vector.toml` sets `drop_on_error = true`, `drop_on_abort = true` and `reroute_dropped = true`.
Every path in the program that does not end in a verified `RedactResponse` ends in `abort`
with a reason:

| what went wrong | the reason on the dropped event |
|---|---|
| the event has no string `message` | `no string .message to redact` |
| `PII_SVC_URL` is not set | `PII_SVC_URL is not set` |
| `pii-svc` cannot be reached | `pii-svc call failed: … Request failed after 3 retries …` |
| the answer is not JSON | `pii-svc answer was not JSON: …` |
| the answer is JSON without a string `redacted_text` and an array `findings` | `pii-svc answer lacks the RedactResponse shape (redacted_text string + findings array)` |

**`http_request` does not expose the HTTP status.** Measured: with the wrong token, Vector did
not report `401`. `http_request` returned `pii-svc`'s `401` body (`unauthorized`) as text, and
the program caught it one step later as "not JSON". That is why the program checks the answer's
shape rather than trusting a call that "succeeded": an error answer would have to be a JSON
object with a string `redacted_text` *and* an array `findings` to be mistaken for a redaction,
which `pii-svc`'s contract does not produce.

**Chosen: dead-letter to a local file, not a plain drop.** Reasons:

- `http_request` retries a refused connection three times inside the call, but no further, and
  Vector 0.63 has no transform that holds the source back until a dependency is healthy (its
  transform list has no `gate`). So while `pii-svc` is down, events fail one by one. A plain
  drop loses them; a dead-letter file keeps them for [replay](#replay).
- The cost is that the dead-letter copy is **unredacted**. It has to live where the original
  log already lives: same host, same permissions, same backup policy. If that is not
  acceptable where you run, delete the `[sinks.dead_letter]` block; events are then dropped
  with only an error line in Vector's own log. Either way nothing unredacted reaches `out`.

A dropped event arrives in `/vector/data/dead-letter.log` as the original event plus a
`metadata.dropped` object: `component_id`, `component_kind`, `component_type`, `reason` (`abort`) and `message`
(the reason from the table above, with the `Authorization` value shown as `***`). One is
reproduced under [Proof](#proof).

## How to run it

### With Docker Compose

```sh
cd integrations/vector
export PII_SVC_TOKEN="$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"   # any throwaway value
docker compose up
docker compose logs --no-log-prefix -f vector | grep '^{'   # redacted events, one JSON object per line
```

`docker compose build` compiles `pii-svc` from the checkout. To use an image you already
have: `TERREDACTAL_IMAGE=<image> docker compose up --no-build`. Compose refuses to start
without `PII_SVC_TOKEN`, and Vector waits for `pii-svc`'s healthcheck before it starts.

Vector reads `fixture.log` and prints the redacted events on stdout; its own log is on
stderr, and `docker compose logs` shows both streams with a `vector-1  | ` prefix on every
line. `--no-log-prefix` drops that prefix so the JSON starts the line and the `grep` matches;
the `grep` then keeps only the redacted events. The compose file
writes the working copy of `fixture.log` with the key-shaped value assembled at start time
(the committed file carries the placeholder `__RUNTIME_KEY_ID__`), so the demo prints the
proof's output. `docker compose down -v` also drops Vector's file checkpoints; without that,
a second `up` re-reads nothing.

### By hand

```sh
docker network create redact
docker run -d --name pii-svc --network redact \
  -e PII_SVC_TOKEN="$PII_SVC_TOKEN" -e PII_NER=false docker.io/webfold/terredactal:v0.1.1
docker run --rm --network redact \
  -e PII_SVC_URL=http://pii-svc:7780 -e PII_SVC_TOKEN="$PII_SVC_TOKEN" \
  -v "$PWD/vector.toml:/vector/vector.toml:ro" -v /path/to/logs:/vector/in \
  timberio/vector:0.63.0-debian --config /vector/vector.toml
```

Point `sources.app.include` at your logs and replace `sinks.out` with your shipper sink.
`PII_SVC_URL` is required; without it every event is dropped with that reason.

## Proof

Produced by `./run-proof.sh` on the build box on 2026-12-10, as written to stdout. The script
starts `pii-svc` with a token generated at run time and `PII_NER=false`, starts Vector with
`vector.toml` unchanged, and feeds it `fixture.log` with the key-shaped value assembled at
run time. `pii-svc` was pinned by digest for this run: the `v0.2.0` tag on that machine had
been re-pointed to a different image between two earlier runs, so the tag is not the evidence,
the digest is.

```text
box: 8 cpus, 72760 MB RAM, 20761 MB available, load 7.63 8.41 9.59
pii-svc image: webfold/terredactal@sha256:a80afa5f71b62f49ee0ebc13b3e50759d751af477c817d135bf120b6e967e745
vector  image: timberio/vector@sha256:66a72f7c2ba5e0a8a188cf8d5ea50eb7f9802b24150190fed33e577eb60bba54
vector  --version: vector 0.63.0 (x86_64-unknown-linux-gnu 62db166 2026-11-30 17:46:15.711340771)

== 1. happy path
timing: pii-svc healthy 308ms after its container started; 9 events in the sink 620ms after the Vector container started

== 2. fail closed: pii-svc stopped while Vector keeps running
PASS  sink output unchanged: 9 lines, expected 9
PASS  appended line absent from the sink output
PASS  appended line is in the dead-letter file (1 line there)
PASS  dead-letter copy carries the drop reason
PASS  Vector still running
dead-letter line as written:
{"file":"/vector/in/app.log","host":"bdfe05b6355e","message":"2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down","metadata":{"dropped":{"component_id":"redact","component_kind":"transform","component_type":"remap","message":"pii-svc call failed: function call error for \"http_request\" at (977:1116): HTTP request failed: Request failed after 3 retries (url: http://proof-pii-3415423:7780/redact, method: POST, headers: { \"Authorization\": \"***\", \"Content-Type\": \"application/json\" })","reason":"abort"}},"source_type":"file","timestamp":"2026-12-10T04:57:47.480077199Z"}

== 3. wrong token: pii-svc refuses, nothing may reach the sink
PASS  sink output is empty (0 lines); all 9 events went to the dead-letter file
PASS  exactly 9 events in the dead-letter file
PASS  dead-letter copies say the answer was not pii-svc's JSON
PASS  Vector still running
what pii-svc answers that token, asked directly:
unauthorized  -> HTTP 401

== 4. onward: the README's http sink, received by a loopback that checks the bearer token
PASS  receiver got all 9 events (9 lines)
PASS  every received event carries the bearer token (9 of 9)
PASS  received messages are the redacted messages
PASS  nothing dead-lettered
one received event as written (token masked):
{"authorization":"Bearer <token>","file":"/vector/in/app.log","host":"0ac215962442","message":"2026-12-10T03:00:00Z INFO  auth login ok user=[EMAIL_ADDRESS] via=web","path":"/v1/logs","source_type":"file","timestamp":"2026-12-10T04:58:21.559471Z"}

== diff against expected.out
identical: 9 lines match expected.out

wall time: 68745ms; failures: 0
```

The first line is the script's own reading of the machine before it starts: `box:` is what
was running at the time (the load is a CPU benchmark that was running throughout).

What each step establishes:

1. **Happy path.** Nine lines in, nine events out. After `timestamp` and `host` are replaced
   with placeholders, the sink's output is identical to [`expected.out`](expected.out).
   `PII_SVC_TOKEN` was set on the server, so a `200` means the bearer header was sent.
2. **Fail closed.** `pii-svc` stopped while Vector kept running; a line appended afterwards
   did not appear in the sink's output and did appear in the dead-letter file with the reason
   attached. Vector stayed up.
3. **Wrong token.** A fresh Vector with a token the server answers with `401` produced an
   empty sink output; all nine events went to the dead-letter file.
4. **Onward.** The `http` sink from [Shipping onward](#shipping-onward) (with a literal token
   in place of its placeholder) delivered all nine redacted events to a loopback `http_server`
   source configured to require the same bearer token. Every received event carried the header.
   A wrong token at that receiver was not tried.

## Proof at the head (native processes)

[`./run-proof-native.sh`](run-proof-native.sh) is the same proof with Vector and `pii-svc` run as native processes against the
service built from this repository (`84347dc5ee4b`, 2026-12-15); `vector.toml` runs as committed. Its output,
as written to stdout (also under [`benchmarks/rerun/2026-12-15/integrations-r7/`](../../benchmarks/rerun/2026-12-15/integrations-r7/)):

```text
vector.toml paths: /vector/in and /vector/data are real directories for this proof
host: 4 cpus, 6144 MB RAM, 6003 MB available, load 2.64 3.36 2.76
pii-svc binary: <workdir>/pii-svc-det sha256:cb48951fc5e40f30a5d9c2ce8cdef122843e05d3945f6cb813701f20a2384aae
vector  binary: <workdir>/vector/vector-x86_64-unknown-linux-musl/bin/vector sha256:075368b3b7bce5c14b4094fb5f2a67febaa7b86ffb173191aa67501ee8e72884
vector  --version: vector 0.63.0 (x86_64-unknown-linux-musl 62db166 2026-11-30 17:46:15.711340771)

== 1. happy path
timing: pii-svc healthy 4ms after it started; 9 events in the sink 206ms after Vector started

== 2. fail closed: pii-svc stopped while Vector keeps running
PASS  sink output unchanged: 9 lines, expected 9
PASS  appended line absent from the sink output
PASS  appended line is in the dead-letter file (1 line there)
PASS  dead-letter copy carries the drop reason
PASS  Vector still running
dead-letter line as written:
{"file":"/vector/in/app.log","host":"<host>","message":"2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down","metadata":{"dropped":{"component_id":"redact","component_kind":"transform","component_type":"remap","message":"pii-svc call failed: function call error for \"http_request\" at (977:1116): HTTP request failed: Request failed after 3 retries (url: http://127.0.0.1:7780/redact, method: POST, headers: { \"Authorization\": \"***\", \"Content-Type\": \"application/json\" })","reason":"abort"}},"source_type":"file","timestamp":"2026-12-15T04:26:55.089050491Z"}

== 3. wrong token: pii-svc refuses, nothing may reach the sink
PASS  sink output is empty (0 lines); all 9 events went to the dead-letter file
PASS  exactly 9 events in the dead-letter file
PASS  dead-letter copies say the answer was not pii-svc's JSON
PASS  Vector still running
what pii-svc answers that token, asked directly:
unauthorized  -> HTTP 401

== 4. onward: the README's http sink, received by a loopback that checks the bearer token
PASS  receiver got all 9 events (9 lines)
PASS  every received event carries the bearer token (9 of 9)
PASS  received messages are the redacted messages
PASS  nothing dead-lettered
one received event as written (token masked):
{"authorization":"Bearer <token>","file":"/vector/in/app.log","host":"<host>","message":"2026-12-10T03:00:00Z INFO  auth login ok user=[EMAIL_ADDRESS] via=web","path":"/v1/logs","source_type":"file","timestamp":"2026-12-15T04:27:02.647103556Z"}

== diff against expected.out
identical: 9 lines match expected.out

wall time: 14982ms; failures: 0
run artifacts: <repo>/integrations/vector/.proof-native
```

Two earlier runs of the same script found the two behaviours the README now states, and are
the reason for the checks as written:

- A wrong token did not make `http_request` fail; it returned the `401` body as text. The
  shape check on the answer was added after that run.
- Pointed at a path the receiver did not accept, the `http` sink logged `Not retriable;
  dropping the request. reason="Default retry strategy: Not Found"` and dropped all nine
  events of the batch. See [Shipping onward](#shipping-onward).

Also run, with the same two images: `docker compose config -q` (clean), and the compose demo
with `--no-build`: `docker compose up` printed nine redacted lines 1 s after Vector started.
A second run of the demo after `docker compose down` (volumes kept) printed nothing: the
file-source checkpoints in the `vector-data` volume held, so the fixture was not re-read.
`docker compose down -v` removes them.

Not measured: throughput, behaviour under load, a hung (rather than refused) `pii-svc`, NER
on, other Vector versions.

## Limits — what this does not do

- **Only `.message` is redacted.** Any other field is shipped as it was. Structured logs with
  PII in several fields need a request per field, or a different design.
- **One blocking request per event.** Vector's own documentation of `http_request` flags it as
  performing synchronous, blocking operations that make it unsuitable for frequent or
  performance-critical workflows (network-related delays). This proof ran nine events; it is no
  throughput measurement.
- **Little retry, no backpressure to the source.** `http_request` retried a refused connection
  three times inside the call, with no setting of its own. When `pii-svc` is down, events fail
  one by one and are dead-lettered. Keep `pii-svc` local to the shipper and restart it first.
- **It trusts `pii-svc`'s answer.** Whatever labels `pii-svc` returns is what ships. Tuning
  what it detects is a `pii-svc` question (`PII_REGEX`, `PII_NER`, `PII_IDENTITY_TERMS`), not
  a Vector one. The proof ran with `PII_NER=false`: the NER pass downloads a model on first
  start and its `PERSON` / `ADDRESS` / `ORGANIZATION` spans depend on that model, so
  `expected.out` would not be reproducible with it on. The Vector config is the same either
  way.
- **The token is an environment variable.** Vector reads it at run time with `get_env_var`,
  so anything that can read the Vector process's environment can read it. Vector's
  documentation recommends its secrets backend over environment variables for sensitive
  values; that is not exercised here.
- **No TLS to `pii-svc`.** `pii-svc` speaks plain HTTP. Keep it on a private network or
  loopback, or terminate TLS in front of it.
- **No config-time interpolation.** Vector disables `${VAR}` substitution in configuration
  files by default since v0.57, and calls the flag that turns it back on
  `--dangerously-allow-env-var-interpolation`. This config reads the environment from VRL
  instead and needs no such flag. A `${PII_SVC_TOKEN}` written in the TOML would not be
  expanded.
- **An `http` sink is not the redaction call.** Vector's `http` sink can POST to `pii-svc`'s
  wire, but a sink never returns a response into the pipeline; pointed at `/redact` it would
  ship the raw event and discard the redacted text. The transform makes the call; the sink
  ships what comes back.

## Shipping onward

Replace `sinks.out` with your shipper sink. For an HTTP receiver, Vector's `http` sink
(stable, at-least-once, acknowledged) takes the bearer token itself. `batch` and `request.*`
below size and retry delivery to that receiver; `pii-svc` never sees these requests.

```toml
[sinks.out]
type = "http"
inputs = ["redact"]
uri = "https://logs.example.invalid/v1/logs"
method = "post"
auth.strategy = "bearer"
auth.token = "SECRET[downstream_token]" # a Vector secrets placeholder, or a literal
encoding.codec = "json"                 # no `ndjson` codec on this sink; json + newline framing is NDJSON
framing.method = "newline_delimited"
batch.max_events = 500
batch.max_bytes = 1000000
request.retry_initial_backoff_secs = 1  # Fibonacci backoff from this, capped by the next line
request.retry_max_duration_secs = 10
request.retry_attempts = 10
```

`vector validate --no-environment --deny-warnings` accepts this block with the rest of
`vector.toml`, and proof step 4 ran it against a loopback receiver with a literal token. Three
things to know before pointing it at a real receiver:

- `auth.token` needs a value Vector can see: a `SECRET[...]` placeholder resolved by a
  configured secrets backend (not exercised here; `vector validate` accepts the placeholder),
  a literal in the file, or the env-interpolation flag from [Limits](#limits--what-this-does-not-do).
- The sink's **default retry strategy does not retry a 4xx**. Measured: a `404` from the
  receiver produced `Not retriable; dropping the request` and dropped the whole batch, nine
  events, with `ERROR` lines in Vector's log. Those events were already redacted; they are
  lost at the sink, not leaked. `retry_strategy.type = "custom"` with
  `retry_strategy.status_codes` retries codes of your choosing instead; not exercised here.
- The sink has no knowledge of `pii-svc`. If the receiver is slow, `batch` and `buffer` hold
  redacted events; they do not feed back to the redaction call.

## Replay

When `pii-svc` is back, the dead-letter file is an input like any other: run a second Vector
with the same transform on three changed paths, writing to wherever `out` goes:

| in `vector.toml` | change to |
|---|---|
| `data_dir` | a directory of its own (checkpoints differ from the live pipeline's) |
| `sources.app.include` | `/vector/data/dead-letter.log` |
| `sinks.dead_letter.path` | a different file, for whatever fails again |

Nothing deduplicates the two files: a replayed copy stays in the first dead-letter file until
you delete it, and a copy that fails again lands in the second.
