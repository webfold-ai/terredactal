# Logstash → pii-svc — UNTESTED

**Status: not run.** The option names below were read from Elastic's documentation for the
`ruby` filter and the `http` output on 2026-12-10. Nothing here was executed against `pii-svc`.
Treat it as the order in which to verify, not as a working integration.

The contract being implemented is the same for every shipper (see [`../README.md`](../README.md)):

```text
POST $PII_SVC_URL/redact      body {"text": <the log message>}      one request per event
                              header Authorization: Bearer $PII_SVC_TOKEN   only when the token is set
200 + {"redacted_text": ...}  -> replace the message with redacted_text, pass the event on
anything else                 -> cancel the event
```

## The `http` output is not the redaction step

The `http` output speaks `pii-svc`'s wire — `format => "json"` with a `mapping` of
`text => "%{message}"` sends exactly `{"text": "..."}` — but an output delivers events to an
endpoint and discards the response. Pointed at `/redact` it would send every raw event to
`pii-svc`, which redacts it and returns the result nowhere, and Logstash would count the
delivery as done (a `200` is a success). The `http` output is for the leg *after* redaction.

## Leg 1: redact in flight with the `ruby` filter

Logstash's `ruby` filter runs Ruby per event, and Logstash's JRuby includes `net/http`, so
unlike Fluent Bit and Cribl there is a documented, built-in place to make the call. Shape only:

```ruby
# pipeline filter block, inside filter { ... }
ruby {
  id => "pii_redact"
  init => '
    require "net/http"
    require "json"
    require "uri"
    URL   = URI(ENV.fetch("PII_SVC_URL").sub(%r{/$}, "") + "/redact")
    TOKEN = ENV["PII_SVC_TOKEN"]
  '
  code => '
    req = Net::HTTP::Post.new(URL.request_uri, "Content-Type" => "application/json")
    req["Authorization"] = "Bearer #{TOKEN}" if TOKEN && !TOKEN.empty?
    req.body = JSON.generate("text" => event.get("message"))
    res = Net::HTTP.start(URL.host, URL.port, open_timeout: 2, read_timeout: 5) { |h| h.request(req) }
    raise "pii-svc #{res.code}" unless res.is_a?(Net::HTTPSuccess)
    redacted = JSON.parse(res.body)["redacted_text"]
    raise "no redacted_text" unless redacted.is_a?(String)
    event.set("message", redacted)
  '
}
```

Fail-closed, as far as the docs go:

- The `ruby` filter has `tag_on_exception`, default `_rubyexception`: if the code raises,
  the event is **tagged and continues**. That is fail-open. To fail closed, the exception has
  to be caught and the event cancelled:

  ```ruby
    begin
      ... the code above ...
    rescue => e
      event.tag("_pii_redact_failed")
      event.cancel                      # fail closed: the event goes no further
    end
  ```

  or leave the raise in place and follow the filter with one that drops tagged events:
  `if "_rubyexception" in [tags] { drop {} }`. Verify both paths (timeout, connection refused,
  401, 400, 5xx, 200 without `redacted_text`) before trusting either.

- No retry: `Net::HTTP` raises, the event is cancelled. A `pii-svc` outage costs the events of
  its duration unless they are parked first (dead-letter queue on the input side, or a
  persistent queue).

- `message` only. Other event fields are untouched; PII in a second field needs a second call.

Limits the docs state about the `ruby` filter: defining methods in `code` "can significantly
reduce throughput — use `init`"; and "this plugin's concurrency-safety depends on your code".
The call is synchronous, once per event, on every `pipeline.workers` thread.

## Leg 2: ship the redacted events onward with the `http` output

```ruby
output {
  if "_pii_redact_failed" not in [tags] {
    http {
      id            => "onward"
      url           => "https://logs.example.invalid/v1/logs"
      http_method   => "post"
      format        => "json_batch"          # or "json": one request per event
      content_type  => "application/json"
      headers       => [ "Authorization", "Bearer ${DOWNSTREAM_TOKEN}" ]   # Logstash env var reference
      retry_failed  => true                  # plugin-level: retries 429/500/502/503/504 indefinitely
      retryable_codes => [429, 500, 502, 503, 504]
      automatic_retries => 1                 # library-level, IO failures
      request_timeout => 40
      pool_max      => 50                    # parallel requests; strict ordering not guaranteed
    }
  }
}
```

Fields, as documented for the `http` output on 2026-12-10:

- `url`, `http_method` (required: `put`, `post`, `patch`, `delete`, `get`, `head`).
- `format`: `json`, `json_batch`, `form`, `message`. `mapping` selects the fields for the JSON
  formats.
- `headers`: a hash; values may contain `%{field}` sprintf.
- Two retry levels. Library: `automatic_retries` (default `1`) covers IO failures, but the
  docs list "connection issues" among the non-retriable ones. Plugin: `retry_failed` retries
  the codes in `retryable_codes` (the docs name 429, 500, 502, 503, 504) indefinitely when true.
- `ignorable_codes`: treat listed non-2xx codes as success. Do not put `401` there.
- `pool_max`: "up to `pool_max` requests in parallel"; ordering is not guaranteed.

## Limits, stated before they are measured

- Nothing here was run. The Ruby is a sketch of the contract, not tested code.
- No TLS between Logstash and `pii-svc`: `pii-svc` speaks plain HTTP, so keep it on a private
  network or loopback.
- The token would come from `ENV`, i.e. the Logstash process's environment (`logstash.yml`
  and wrapper settings can also supply it). It is readable by anything that can read that
  process's environment.
