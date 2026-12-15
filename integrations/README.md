# Integrations

`pii-svc` is a redaction side-car: an HTTP service that takes a piece of text and returns it
redacted. Nothing is collected, shipped or stored by it. Every integration here is therefore one
shape:

```text
shipper reads an event  ->  POST the text to pii-svc, replace it with redacted_text  ->  ship onward
```

No integration is a compiled plugin. Where a shipper can make an HTTP call in its pipeline and
use the response, the integration is configuration. Where it cannot, that is stated.

## The five questions every shipper has to answer

| question | the answer, from `openapi.yaml` |
|---|---|
| What is on the wire? | `POST /redact` with `{"text": "..."}` → `200` `{"redacted_text": "...", "findings": [...]}`; `400` for any other body; `401` when the server has `PII_SVC_TOKEN` set and the request lacks `Authorization: Bearer <token>`. `GET /healthz` → `ok` (liveness only). |
| Can it batch? | No. `RedactRequest` has one `text` field and `additionalProperties: false`. One request per event. |
| What happens when redaction fails? | The event must not ship as-is. Most shippers default to the opposite (pass the original through when a transform errors), so each config names the switch that makes it fail closed and says whether failed events are dropped or dead-lettered. |
| Which part of the event is redacted? | Only the text that is sent. A log line with PII in two fields needs two calls, or a redesign: the other fields are invisible to `pii-svc`. |
| Was it run? | See the table. |

## Status

Every row was run against `pii-svc`; each directory holds the proof script and its output, with
the date and the versions it ran.

| shipper | status | where |
|---|---|---|
| Vector 0.63.0 | **TESTED** (2026-12-10, in containers). The committed config was run against the `pii-svc` image; the sink's output was diffed against a committed `expected.out`; the fail-closed path and the bearer check were exercised. | [`vector/`](vector/) |
| Fluent Bit 5.2.1 | **TESTED** (2026-12-15, native processes). A `lua` filter calls `pii-svc` once per record through `curl` and checks the answer's shape; a record that does not come back redacted is dropped. Happy path, fail-closed and a wrong token were exercised. | [`fluent-bit/`](fluent-bit/) |
| Logstash 9.5.7 | **TESTED** (2026-12-15, native processes). A `ruby` filter calls `pii-svc` once per event through `net/http`; a failed event is cancelled and its unredacted copy goes to a dead-letter file with the reason. Happy path, fail-closed and a wrong token were exercised. | [`logstash/`](logstash/) |

Cribl Stream has no row: its documented pipeline functions (Eval, Code, Lookup; read on
2026-12-10) make no in-pipeline HTTP call, so the redaction happens in the hop before it, for
example Vector with [`vector/vector.toml`](vector/vector.toml).

Re-running each directory's `run-proof.sh` is what keeps its row TESTED; each README says what
its proof checks and what it needs.

## What applies to all of them

- **One synchronous request per event, with no retry inside the call.** Put `pii-svc` on the
  same host or private network as the shipper. These configs use plain `http`: there is no TLS
  between shipper and `pii-svc` in any of them.
- **The token is a shared secret.** `PII_SVC_TOKEN` is whatever the shipper presents and the
  server accepts; it carries no scopes and does not expire. Generate it per deployment.
- **Redaction is only as wide as the field you send.** `pii-svc` redacts the text it is given;
  a log event's other fields are invisible to it.
- **Fixtures carry no real PII and no credentials.** The identifiers in `vector/fixture.log`
  are published test values (the ATO's test TFN, the ABN from its algorithm description, a
  Visa test card number), a Medicare-shaped number from this repository's own tests, or
  invented. Anything key-shaped is assembled when the proof runs, never committed.
