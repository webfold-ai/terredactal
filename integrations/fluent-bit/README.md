# Fluent Bit → pii-svc — UNTESTED

**Status: not run.** The option names below were read from Fluent Bit's documentation for the
`http` output and the `lua` filter on 2026-12-10. Nothing here has been executed against
`pii-svc`. Treat it as the order in which to verify, not as a working integration.

The contract being implemented is the same for every shipper (see [`../README.md`](../README.md)):

```text
POST $PII_SVC_URL/redact      body {"text": <the log message>}      one request per event
                              header Authorization: Bearer $PII_SVC_TOKEN   only when the token is set
200 + {"redacted_text": ...}  -> replace the message with redacted_text, pass the event on
anything else                 -> do not ship the event
```

## The `http` output is not the redaction step

`[OUTPUT] Name http` speaks `pii-svc`'s wire: it POSTs JSON bodies, takes arbitrary `header`
pairs, and retries. But an output *delivers* records to an endpoint and discards the response.
Pointed at `/redact` it would send every raw record to `pii-svc`, which redacts it and returns
the result nowhere, and Fluent Bit would count the delivery as done. `log_response_payload`
(default `true`) copies that response into Fluent Bit's own log, which is not a place to put
redacted text either.

A filter has to make the call, because only a filter can rewrite the record.

## Leg 1: redact in flight

Fluent Bit has no built-in filter that calls an HTTP service and uses the response. Its
documented escape hatch is the `lua` filter. Its callback returns `code, timestamp, record`:

| return code | effect |
|---|---|
| `-1` | drop the record |
| `0` | keep the record unchanged |
| `1` | replace the record with the returned one |

Two things follow for fail-closed. With `protected_mode on` (the default) a Lua error drops the
record, which is the right direction. But `0` keeps the **original** record, so a callback that
"fails soft" with `return 0, 0, record` ships unredacted text. Fail closed means: every failure
path returns `-1`.

The `lua` filter's documentation describes the standard Lua library and the record, and does
not document an HTTP client. Calling `pii-svc` from Lua therefore means one of:

- shelling out from the callback (`io.popen` with `curl`: one process per record), or
- putting something that *can* make the call in front of Fluent Bit, for example Vector with
  [`../vector/vector.toml`](../vector/vector.toml), or
- a WASM filter.

None of the three is verified here.

```ini
[FILTER]
    Name              lua
    Match             *
    script            pii_redact.lua
    call              redact
    protected_mode    on
```

```lua
-- pii_redact.lua: shape only. The HTTP call is the part Fluent Bit does not provide.
function redact(tag, ts, record)
  local ok, redacted = pcall(call_pii_svc, record.MESSAGE)   -- to be written
  if not ok or redacted == nil then
    return -1, 0, nil            -- fail closed: 401, 400, 5xx, timeout, refused connection
  end
  record.MESSAGE = redacted
  return 1, ts, record
end
```

## Leg 2: ship the redacted records onward with the `http` output

After leg 1 the records are redacted; the `http` output is for delivering them to whatever
comes next.

```ini
[OUTPUT]
    Name              http
    Match             *
    Host              logs.example.invalid
    Port              443
    URI               /v1/logs
    Format            json_lines
    Json_Date_Key     false
    Http_Method       POST
    header            Authorization Bearer ${DOWNSTREAM_TOKEN}
    tls               on
    tls.verify        on
```

Fields, as documented for the `http` output on 2026-12-10:

- `Host` / `Port` (default `80`) / `URI`: the target.
- `Http_Method`: `POST` (default), `PUT`, or `PATCH`.
- `Format`: `json` (default), `json_stream`, `json_lines`, `msgpack`, `gelf`.
- `Json_Date_Key`: name of the time key in the output record; `false` removes it.
- `header`: one `Name Value` pair per line, repeatable.
- `body_key` / `headers_key`: send one request **per record** using a record key as the raw
  body (`headers_key` is required alongside it). Together with `Format json` +
  `Json_Date_Key false` these are the two ways to make the output produce a `{"text": ...}`
  body — which, per the first section, is the thing not to point at `/redact`.
- `http.response_timeout`: default `60s`. `workers`: default `2`.
- Retries are the generic output scheduler's (`Retry_Limit` and friends), not specific to this
  output; read them before relying on a number.

## Limits, stated before they are measured

- The `lua` callback runs synchronously on the flush path, once per record. A slow `pii-svc`
  slows the pipeline; it does not drop data by itself.
- If leg 1 shells out to `curl`, that is a process per record. Not a throughput design.
- Nothing here is TLS between Fluent Bit and `pii-svc`; `pii-svc` speaks plain HTTP, so keep it
  on a private network or loopback.
- The token would be read from the environment by the Lua script (`os.getenv`), which is
  readable by anything that can read the Fluent Bit process's environment.
