# Logstash → pii-svc — redact `message` in flight, fail closed, with a dead-letter file

**Status: TESTED** (Logstash 9.5.7, 2026-12-15, against `pii-svc` built from this repository's
`main` at the commit named under [Proof](#proof); the proof script and its output are committed
here). Every event's `message` goes through `POST /redact`; an event whose redaction failed is
cancelled, so it goes no further, and its unredacted copy is written to a dead-letter file with the
reason.

The contract is the same for every shipper (see [`../README.md`](../README.md)):

```text
POST $PII_SVC_URL/redact      body {"text": <the log message>}      one request per event
                              header Authorization: Bearer $PII_SVC_TOKEN   only when the token is set
200 + {"redacted_text": ...}  -> replace the message with redacted_text, pass the event on
anything else                 -> cancel the event (a copy goes to the dead-letter file)
```

## Why a filter, not the `http` output

The `http` output speaks `pii-svc`'s wire - `format => "json"` with a `mapping` of
`text => "%{message}"` sends exactly `{"text": "..."}` - but an output delivers events to an
endpoint and discards the response. Pointed at `/redact` it would send every raw event to
`pii-svc`, which redacts it and returns the result nowhere, and Logstash would count the delivery
as done (a `200` is a success). The `http` output is for the leg *after* redaction.

Logstash's `ruby` filter runs Ruby per event, and Logstash's JRuby includes `net/http`, so there
is a built-in place to make the call. [`pipeline.conf`](pipeline.conf) is the whole integration:

- **The call.** `Net::HTTP::Post` to `$PII_SVC_URL/redact` with `{"text": message}`, the bearer
  header when `PII_SVC_TOKEN` is set, a 2 s open timeout and a 10 s read timeout. A non-2xx
  answer raises; the answer must be a JSON object with a string `redacted_text` and an array
  `findings` (the `RedactResponse` shape of [`openapi.yaml`](../../openapi.yaml)) before it is used.
- **Fail closed.** The `ruby` filter's `tag_on_exception` default would let a raised event continue
  (tagged `_rubyexception`), which is fail-open. The code rescues every error itself, writes the
  unredacted event and the reason to `$PII_SVC_DEAD_LETTER`, and cancels the event. Nothing that
  failed redaction reaches an output.
- **The dead-letter file.** The cost of cancelling is the event; the file keeps it for replay. The
  copy is **unredacted**: keep it where the original log already lives (same host, permissions,
  backup policy). Unset `PII_SVC_DEAD_LETTER` to drop failed events instead.
- **No retry.** `Net::HTTP` raises on a refused connection or a timeout and the event is cancelled.
  A `pii-svc` outage costs the events of its duration unless they are parked first (a persistent
  queue, or a replay from the dead-letter file once `pii-svc` is back).

The `file` output writes the redacted events as JSON lines (`format => "json"`). Replace it with
your shipper output; for an HTTP receiver, the `http` output takes the bearer token in `headers`
and retries `429`/`5xx` with `retry_failed => true`.

## Variables

`${VAR}` in `pipeline.conf` comes from the Logstash process's environment:

| variable | meaning |
|---|---|
| `PII_SVC_URL` | required, e.g. `http://pii-svc:7780`; the filter adds `/redact` |
| `PII_SVC_TOKEN` | optional: sent as `Authorization: Bearer <token>` when set and non-empty |
| `PII_SVC_DEAD_LETTER` | the dead-letter file; unset drops failed events instead |
| `FIXTURE`, `SINCE_DB`, `OUT` | the proof's input file, the `file` input's position database and the output file; a real deployment replaces the `file` input with its own source |

## Proof

Produced by [`./run-proof.sh`](run-proof.sh) on 2026-12-15, as written to stdout. The script
starts `pii-svc` (built from this repository, `--no-default-features`, so no model download) with a
token generated at run time, runs Logstash natively with `pipeline.conf` unchanged (`-w 1`,
`LS_JAVA_OPTS=-Xmx512m`), and feeds it `fixture.log` with the key-shaped value assembled at run
time. It needs `curl`, `jq`, a Logstash home directory (`LOGSTASH_HOME`, with `bin/logstash` inside)
and the `pii-svc` binary (`PII_SVC_BIN`).

```text
<!-- PROOF-OUTPUT -->
```

What each step establishes:

1. **Happy path.** Nine lines in, nine events out. With every event reduced to `{"message": ...}`
   the output is identical to [`expected.out`](expected.out). `PII_SVC_TOKEN` was set on the
   server, so a `200` means the bearer header was sent. The time to first output includes the
   JVM start-up.
2. **Fail closed.** `pii-svc` stopped while Logstash kept running; a line appended afterwards did
   not appear in the output and did appear in the dead-letter file with the reason attached.
   Logstash stayed up.
3. **Wrong token.** A fresh Logstash with a token the server answers with `401` produced an empty
   output; all nine events went to the dead-letter file, each saying `HTTP 401`. Logstash stayed up.

Not measured: throughput, behaviour under load, a hung (rather than refused) `pii-svc`, NER on,
`pipeline.workers` above 1, other Logstash versions.

## Limits

- **One blocking request per event**, on every `pipeline.workers` thread. A slow `pii-svc` slows
  the pipeline. Keep `pii-svc` local to Logstash.
- **Only `message` is redacted.** Other event fields are untouched; PII in a second field needs a
  second call.
- **The dead-letter copy is unredacted.** Keep that file where the original log lives, or unset
  `PII_SVC_DEAD_LETTER` and lose failed events instead.
- **The token is an environment variable.** It is readable by anything that can read the Logstash
  process's environment.
- **No TLS to `pii-svc`.** `pii-svc` speaks plain HTTP: keep it on a private network or loopback.
