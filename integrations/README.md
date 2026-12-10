# Integrations

`pii-svc` is a redaction side-car: an HTTP service that takes a piece of text and returns it
redacted. It does not collect, ship or store logs. Every integration here is therefore one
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
| Which part of the event is redacted? | Only the text that is sent. A log line with PII in two fields needs two calls, or a redesign. |
| Was it run? | See the table. |

## Status

| shipper | status | where |
|---|---|---|
| Vector 0.63.0 | **TESTED.** The committed config was run against the `pii-svc` image; the sink's output was diffed against a committed `expected.out`; the fail-closed path and the bearer check were exercised and recorded. | [`vector/`](vector/) |
| Fluent Bit | **UNTESTED.** Config shape and option names read from Fluent Bit's docs on 2026-12-10; nothing was run. | [`fluent-bit/README.md`](fluent-bit/README.md) |
| Cribl Stream | **UNTESTED.** See the note: the function set documented on 2026-12-10 has no in-pipeline HTTP call, so the pattern differs. | [`cribl/README.md`](cribl/README.md) |
| Logstash | **UNTESTED.** Config shape and option names read from Elastic's docs on 2026-12-10; nothing was run. | [`logstash/README.md`](logstash/README.md) |

An UNTESTED note is a place to start verifying, not a working integration. Re-running
`vector/run-proof.sh` is what keeps the Vector row TESTED; see its README for what it checks.

## What applies to all of them

- **One synchronous request per event, with no retry inside the call.** Put `pii-svc` on the
  same host or private network as the shipper. These configs use plain `http`: there is no TLS
  between shipper and `pii-svc` in any of them.
- **The token is a shared secret.** `PII_SVC_TOKEN` is whatever the shipper presents and the
  server accepts; it carries no scopes and does not expire. Generate it per deployment.
- **Redaction is only as wide as the field you send.** `pii-svc` redacts the text it is given;
  it does not know a log event's other fields exist.
- **Fixtures carry no real PII and no credentials.** The identifiers in `vector/fixture.log`
  are published test values (the ATO's test TFN, the ABN from its algorithm description, a
  Visa test card number), a Medicare-shaped number from this repository's own tests, or
  invented. Anything key-shaped is assembled when the proof runs, never committed.
