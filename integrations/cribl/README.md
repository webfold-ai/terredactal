# Cribl Stream → pii-svc — UNTESTED

**Status: not run, and not configurable as stated for the other shippers.** This note was
written from Cribl's documentation on 2026-12-10 (Functions, Code Function, Eval Function,
Lookup Function, Webhook Destination, Secrets). No Cribl instance was available, so nothing was
executed. Read it as a finding about the product's documented limits, with a pattern that
follows from it.

The contract being implemented is the same for every shipper (see [`../README.md`](../README.md)):
one `POST /redact {"text": ...}` per event, bearer token when set, replace the text with
`redacted_text`, never ship an event whose redaction failed.

## Finding: no documented in-pipeline HTTP call

Cribl Stream's pipeline is Source → Route → Pipeline (Functions) → Destination. A redaction
step has to be a Function, because only a Function can rewrite `_raw`. As documented:

- The **Eval Function** evaluates JavaScript *expressions* per event and explicitly blocks
  references to internal objects (`C.internal` is refused).
- The **Code Function** runs JavaScript but forbids `Promise`, `setTimeout`, `setInterval` —
  so there is no async I/O from it.
- The **Lookup Function** enriches from local files (CSV, `.csv.gz`, `.mmdb`); the **Redis
  Function** from Redis. Neither is an HTTP client.
- The global `C` object documented for expressions covers encoding, crypto, time, lookups,
  masking, secrets and network *address* helpers (`C.Net.*`). No request/response method
  appears in the documentation read for this note.

So, as documented, a Cribl Pipeline cannot itself make the `POST /redact` and use the response.

A **Destination** is not a way around this. The Webhook Destination can speak `pii-svc`'s wire
(NDJSON, JSON Array, Custom or Advanced payload; `Auth token` or `Auth token (text secret)`
authentication, which is the bearer header; backpressure: block, drop, or persistent queue), but
a Destination delivers events and discards the response. Pointed at `/redact` it would ship raw
events to `pii-svc` and throw the redacted text away.

## The pattern that follows

Do the redaction in a hop Cribl receives from, not inside Cribl:

```text
producers → Vector (integrations/vector/vector.toml: redact, fail closed) → Cribl Stream → Destinations
                                                                        ↳ pii-svc side-car
```

Cribl keeps doing what it is for — routing, reduction, enrichment from files and Redis,
destinations with persistent queues — and receives already-redacted events. That hop is
TESTED for Vector; see [`../vector/README.md`](../vector/README.md).

If a Cribl deployment does have a Function that can make an HTTP call per event and act on the
response (a Pack, or a version newer than the documentation listed above), it has to implement
the same contract and the same fail-closed rule as every other shipper:

```text
POST $PII_SVC_URL/redact   body {"text": __e._raw}          one request per event
                           header Authorization: Bearer <token, via C.Secret or C.env>
200 + redacted_text        -> __e._raw = redacted_text; pass the event on
anything else              -> drop the event (do not let it continue to the Route)
```

Verify before trusting it: what the Function does on timeout, on 5xx and on 401; whether it
retries; and whether the token stays out of Cribl's internal logs and diag bundles.

## Limits, stated before they are measured

- Nothing here was run. The diagram is a design, not a proof.
- Cribl's own **Mask Function** redacts inside Cribl. It is not `pii-svc`: it is a different
  detector doing a different job, and this repository makes no claim about what it finds.
- If the Vector hop is used, Vector's limits apply to it; see its README.
