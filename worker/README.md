# pii-worker — Cloudflare Worker (`/redact` API and static assets)

A [workers-rs](https://github.com/cloudflare/workers-rs) Worker that runs the deterministic tier of
[`pii-core`](../crates/pii-core) (regex + checksum, secrets, international IDs, identity, resonance;
no ONNX, so it fits the Workers wasm sandbox) and does two things with it:

1. **`POST /redact`** — the `pii-svc` wire contract, for programmatic clients that want a hosted
   endpoint instead of self-hosting `pii-svc`.
2. **Serves the static files staged in `./public/`** at the Worker's URL. The browser app that used
   to live in this repository was split out on 2026-09-27 and is built from its own repository;
   its static build is staged into `public/` before a deploy, and redaction in that app still happens
   entirely in the browser.

```text
GET  /healthz                    -> 200 "ok"
POST /redact  { "text": "..." }  -> 200 { "redacted_text": "...",
                                          "findings": [ { entity_type, start, end, score }, ... ] }
*                                -> the static web app (SPA fallback to index.html)
```

`/redact` is **stateless, no-auth, open-CORS** and logs/stores nothing — the only
thing a caller can do is redact their own text. Put Cloudflare rate-limiting in
front if you expose it widely.

```bash
curl -s https://<your-worker>/redact -H 'content-type: application/json' \
     -d '{"text":"email jane.doe@example.com, TFN 123456782"}'
```

## Deploy

Prerequisites: a Cloudflare account, `npx wrangler` (Wrangler 4+), Rust + the wasm
target (`rustup target add wasm32-unknown-unknown`), and
`cargo install worker-build@0.8`.

```bash
mkdir -p public && cp -a <the web app's static build>/. public/   # optional: the static assets
npx wrangler deploy      # builds the worker wasm (via ./build.sh) + uploads ./public
```

`wrangler deploy --dry-run` validates the bundle without publishing; CI runs it with a
placeholder `public/index.html` ([`apps.yml`](../.github/workflows/apps.yml)).

## Files

```
worker/
  Cargo.toml         standalone workspace; worker + pii-core (no-default-features)
  src/lib.rs         the fetch handler: /healthz, /redact, else -> ASSETS
  wrangler.toml      build command + [assets] (static app, SPA fallback)
  build.sh           wraps `worker-build` (see note below)
  .cargo/config.toml enables the wasm reference-types feature
```

## Note: `build.sh`

`wrangler`'s build command is `./build.sh`, not `worker-build` directly. That's a
workaround for a worker-build 0.8.5 / wasm-bindgen 0.2.125 incompatibility: the
abort-handler "catch wrappers" need an externref table that only gets created
when `wasm-bindgen --reference-types` runs, but worker-build doesn't pass that
flag. `build.sh` wraps worker-build's cached `wasm-bindgen` so the flag is always
added. It's idempotent and version/arch-agnostic; delete it once worker-build
passes `--reference-types` itself. See the comments in `build.sh` for detail.
