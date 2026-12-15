# Fluent Bit → pii-svc — redact `message` in flight, fail closed

**Status: TESTED** (Fluent Bit 5.2.1, 2026-12-15, against `pii-svc` built from this repository at
`84347dc5ee4b`; the proof script and its output are committed here and under
[`benchmarks/rerun/2026-12-15/integrations-r7/`](../../benchmarks/rerun/2026-12-15/integrations-r7/)). Every record's `message` goes through `POST /redact`; a record whose redaction did not come
back as `pii-svc`'s `RedactResponse` is dropped, never shipped unredacted.

The contract is the same for every shipper (see [`../README.md`](../README.md)):

```text
POST $PII_SVC_URL/redact      body {"text": <the log message>}      one request per record
                              header Authorization: Bearer $PII_SVC_TOKEN   only when the token is set
200 + {"redacted_text": ...}  -> replace the message with redacted_text, pass the record on
anything else                 -> drop the record
```

## Why a filter, not the `http` output

`[OUTPUT] Name http` speaks `pii-svc`'s wire: it POSTs JSON bodies, takes arbitrary `header` pairs,
and retries. But an output *delivers* records to an endpoint and discards the response. Pointed at
`/redact` it would send every raw record to `pii-svc`, which redacts it and returns the result
nowhere, and Fluent Bit would count the delivery as done. `log_response_payload` (default `true`)
copies that response into Fluent Bit's own log, which is the wrong place for redacted text. The
`http` output is for the leg *after* redaction.

Fluent Bit has no built-in filter that calls an HTTP service and uses the response. Its documented
escape hatch is the `lua` filter, whose callback returns `code, timestamp, record`:

| return code | effect |
|---|---|
| `-1` | drop the record |
| `0` | keep the record unchanged |
| `1` | replace the record with the returned one |

Two things follow for fail-closed. With `protected_mode on` (the default) a Lua error drops the
record, which is the right direction. But `0` keeps the **original** record, so a callback that
"fails soft" with `return 0, 0, record` ships unredacted text. Fail closed means: every failure path
returns `-1`. Fluent Bit's Lua has no HTTP client, so [`pii_redact.lua`](pii_redact.lua) runs `curl`
once per record through `io.popen` (the request body and the `Authorization` header go through a
temp file each, so the token never appears on a command line), checks the answer's shape, and
returns `1` with the new `message`, or `-1` on anything else.

## The configuration

[`fluent-bit.conf`](fluent-bit.conf): a `tail` input over JSON-lines files (`{"message": ...}` per
line), the `lua` filter, and a `file` output in `plain` format (JSON lines). The paths and the
service address come from the environment, which Fluent Bit expands in configuration values:

| variable | read by | meaning |
|---|---|---|
| `PII_SVC_URL` | the Lua script | required, e.g. `http://pii-svc:7780`; the script adds `/redact` |
| `PII_SVC_TOKEN` | the Lua script | optional: sent as `Authorization: Bearer <token>` when set and non-empty |
| `PII_SVC_FIXTURE_DIR` | the config | the directory the `tail` input reads (`*.jsonl`) |
| `PII_SVC_RUN_DIR` | the config | where the tail position database and `out.jsonl` go |
| `PII_SVC_DIR` | the config | the directory holding `pii_redact.lua` (this one) |

Point `Path` at your logs and replace the `file` output with your shipper output. For an HTTP
receiver, `[OUTPUT] Name http` takes the bearer token as a `header` line; it delivers redacted
records, which is what it is for.

## Proof

Produced by [`./run-proof.sh`](run-proof.sh) on 2026-12-15, as written to stdout. The script
starts `pii-svc` (built from this repository, `--no-default-features`, so no model download) with a
token generated at run time, runs Fluent Bit natively with `fluent-bit.conf` unchanged, and feeds
it `fixture.jsonl` with the key-shaped value assembled at run time. It needs `curl`, `jq`, the
Fluent Bit binary (`FLUENT_BIT_BIN`) and the `pii-svc` binary (`PII_SVC_BIN`).

```text
host: 4 cpus, 6144 MB RAM, load 4.16 3.73 2.85
fluent-bit --version: Fluent Bit v5.2.1
pii-svc binary: <workdir>/pii-svc-det (sha256 cb48951fc5e40f30...)

== 1. happy path
timing: pii-svc healthy 4ms after it started; 9 events in the sink 3009ms after Fluent Bit started

== 2. fail closed: pii-svc stopped while Fluent Bit keeps running
PASS  sink output unchanged: 9 lines, expected 9
PASS  appended line absent from the sink output
PASS  Fluent Bit still running

== 3. wrong token: pii-svc refuses, nothing may reach the sink
what pii-svc answers that token, asked directly:
unauthorized  -> HTTP 401
PASS  sink output is empty (0 lines)
PASS  Fluent Bit still running
Fluent Bit log lines (tail):
[2026/12/15 04:26:17.598] [ info] [input:tail:tail.0] db: delete unmonitored stale inodes from the database: count=0
[2026/12/15 04:26:17.603] [ info] [sp] stream processor started
[2026/12/15 04:26:17.603] [ info] [engine] Shutdown Grace Period=5, Shutdown Input Grace Period=2
[2026/12/15 04:26:17.603] [ info] [output:file:file.0] worker #0 started
[2026/12/15 04:26:17.638] [ info] [input:tail:tail.0] inotify_fs_add(): inode=1076743 watch_fd=1 name=<repo>/integrations/fluent-bit/.proof/in/app.jsonl

== diff against expected.out
identical: 9 lines match expected.out

wall time: 34916ms; failures: 0
run artifacts: <repo>/integrations/fluent-bit/.proof
```

What each step establishes:

1. **Happy path.** Nine records in, nine out. With every record reduced to `{"message": ...}` the
   output is identical to [`expected.out`](expected.out). `PII_SVC_TOKEN` was set on the server,
   so a `200` means the bearer header was sent.
2. **Fail closed.** `pii-svc` stopped while Fluent Bit kept running; a record appended afterwards
   did not appear in the output. Fluent Bit stayed up. (A dropped record leaves no trace in
   Fluent Bit's log; the check is that the output is unchanged after a fixed wait.)
3. **Wrong token.** A fresh Fluent Bit with a token the server answers with `401` produced an
   empty output; Fluent Bit stayed up.

Not measured: throughput, behaviour under load, a hung (rather than refused) `pii-svc`, NER on,
other Fluent Bit versions.

## Limits

- **One `curl` process per record.** The `lua` callback runs synchronously on the flush path; a
  slow `pii-svc` slows the pipeline, and a process per record caps throughput. Point `pii-svc`
  at the same host.
- **Only `message` is redacted.** Any other field of the record ships as it was.
- **Dropped records are gone.** Fluent Bit has no dead-letter sink for a record a filter returns
  `-1` for. If the record must be kept for replay, write it from the Lua script before returning
  `-1` (the pattern [`../logstash/pipeline.conf`](../logstash/pipeline.conf) uses).
- **The token is an environment variable.** `os.getenv` reads it, so anything that can read the
  Fluent Bit process's environment can read it.
- **No TLS to `pii-svc`.** `pii-svc` speaks plain HTTP: keep it on a private network or loopback.
