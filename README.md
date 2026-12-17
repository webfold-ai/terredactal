# terredactal — sovereign PII detection & redaction (Rust)

![pii-svc social preview](assets/social-card.png)

[![tests](https://github.com/webfold-ai/terredactal/actions/workflows/tests.yml/badge.svg)](https://github.com/webfold-ai/terredactal/actions/workflows/tests.yml)
[![codeql](https://github.com/webfold-ai/terredactal/actions/workflows/codeql.yml/badge.svg)](https://github.com/webfold-ai/terredactal/actions/workflows/codeql.yml)
[![licence](https://img.shields.io/badge/licence-Apache--2.0-blue.svg)](LICENSE)

`terredactal` is a self-hosted HTTP service (and a workspace of Rust crates) for
detecting and redacting personally-identifiable information in free-form text.
It is designed for **sovereign deployments** — no managed cloud, no data egress,
permissive-only dependencies, single static binary.

## Try it

Two lines to a first redaction against `docker.io/webfold/terredactal:v0.1.1`
(published on Docker Hub for `linux/amd64` and `linux/arm64`). The GLiNER-PII
model (673 MB) downloads into the container on first start, so the second line
waits for `/healthz` first.

```bash
docker run -d -p 127.0.0.1:7780:7780 webfold/terredactal:v0.1.1
for i in $(seq 1 60); do curl -sf http://127.0.0.1:7780/healthz >/dev/null && break; sleep 1; done; curl -s http://127.0.0.1:7780/redact -H 'content-type: application/json' -d '{"text":"email jane.doe@example.com, TFN 123456782, call 0412 345 678"}' | jq
```

Output of `pii-svc` built from this repository on 2026-12-15, the same with
the GLiNER-PII NER pass on or off for this input (the receipt is
[`benchmarks/rerun/2026-12-15/`](benchmarks/rerun/2026-12-15/README.md); the
published `v0.1.1` image predates the NER/TFN overlap fix until the next
tagged release):

```json
{
  "redacted_text": "email [EMAIL_ADDRESS], TFN [AU_TFN], call [PHONE_NUMBER]",
  "findings": [
    {
      "entity_type": "EMAIL_ADDRESS",
      "start": 6,
      "end": 26,
      "score": 1.0
    },
    {
      "entity_type": "AU_TFN",
      "start": 32,
      "end": 41,
      "score": 1.0
    },
    {
      "entity_type": "PHONE_NUMBER",
      "start": 48,
      "end": 60,
      "score": 0.9
    }
  ]
}
```

```text
GET  /healthz                       -> 200  ok
POST /redact   { "text": "..." }    -> 200  { "redacted_text": "...",
                                              "findings": [
                                                { "entity_type", "start", "end", "score" }, ...
                                              ] }
```

`findings` offsets are **byte offsets into the original `text`** (`end`
exclusive); `redacted_text` is the input with every detected span replaced by
`[ENTITY_TYPE]`. Optional bearer auth: set `PII_SVC_TOKEN` and `/redact` then
requires `Authorization: Bearer <token>`.

## How it detects

Five passes (the fifth opt-in), then merge — on overlap the **earlier start wins, then the higher score** (a checksum-validated hit beats a looser one at the same place); NER hits always yield to the deterministic ones:

1. **Deterministic regex + checksum** (`pii-core::regex_pass` + `pii-core::intl`,
   score `1.0`, IPs / shape-only IDs `0.9`):
   `EMAIL_ADDRESS`, `IP_ADDRESS` (IPv4 **and** IPv6), `PHONE_NUMBER` (AU, US/NANP,
   and international E.164), `CREDIT_CARD` (Luhn-validated), `AU_TFN` (9 digits,
   weighted mod-11 — weights 1,4,3,7,5,8,6,9,10), `AU_ABN` (11 digits, subtract 1
   from the first digit then weighted mod-89 — weights
   10,1,3,5,7,9,11,13,15,17,19), `AU_MEDICARE` (weights 1,3,7,9,1,3,7,9 on the
   first 8 digits, sum % 10 == 9th digit), `AU_ACN` (9 digits, weights
   8,7,6,5,4,3,2,1 on the first 8, check digit `(10 - sum % 10) % 10`; **only
   reported directly after an ACN or company keyword** — `ACN`, `A.C.N.`,
   `Australian Company Number`, `company number`, or a `Pty Ltd` / `Pty Limited`
   / `Proprietary Limited` / `Ltd` suffix — because one nine-digit number in ten
   passes the check by chance; with a TFN keyword a number valid as both stays a
   TFN).

   **International identifiers** (`pii-core::intl`) — checksum-validated where a
   public algorithm exists (ISO 7064, Verhoeff, Luhn, mod-11 / mod-97): `US_SSN`,
   `IBAN`, `UK_NHS` / `UK_NINO`, `ES_DNI` / `ES_NIE`, `FR_NIR`, `PL_PESEL` /
   `PL_NIP`, `NL_BSN`, `DE_STEUER_ID`, `IT_CF`, `KR_RRN`, `SG_NRIC`, `CN_RIC`,
   `IN_PAN` / `IN_AADHAAR`, `JP_MYNUMBER` / `JP_CORP`, `TR_TCKN`, `TH_NID`,
   `TW_NID`, `NZ_IRD`, `IL_ID`, `AE_EID`, `SA_ID`, plus `URL`. Locales with no
   public checksum (`ID_NIK`, `MY_NRIC`, `VN_CCCD`, `PH_TIN`) and collision-prone
   bare-digit IDs are **context-gated** — only emitted near a matching keyword —
   to hold precision.

2. **Secrets / credentials** (`pii-core::secrets`, score `1.0`):
   PEM private-key blocks (`PRIVATE_KEY`), provider API-key prefixes (Anthropic,
   OpenAI, GitHub, GitLab, AWS, Google, Slack, Stripe, Shopify, SendGrid,
   Twilio, Mailgun, Mailchimp; `API_KEY`), JWTs (`JWT`), and `keyword=VALUE`
   credential assignments (`SECRET`). Shape-only detection — no live
   verification. This has a similar purpose to trufflehog and gitleaks; the same
   detectors back the `pii-svc scan` subcommand for CI gating.

3. **Identity denylist** (`pii-core::identity`, score `1.0`):
   operator-supplied literal names / handles loaded from `PII_IDENTITY_FILE` or
   `PII_IDENTITY_TERMS`, redacted as `PERSON` / `USERNAME` / `HOST`. Empty by
   default — the service stays generic until you opt in.

4. **Contextual NER** (`pii-core::ner`, score ≈ `0.6`):
   a **GLiNER-PII ONNX model** run through [`gline-rs`][gline-rs] (the Rust
   GLiNER inference engine; ONNX via `ort`). GLiNER is zero-shot: it's given
   the text plus a fixed PII label set (person name, location, street address,
   organization, date of birth, passport / driver-licence / bank-account
   numbers, username, password) and returns spans for the contextual things
   regex can't catch. The model (`PII_MODEL_ID`, default
   [`knowledgator/gliner-pii-base-v1.0`][gliner-pii] — Apache-2.0, ~60 PII
   categories, CPU-friendly; alternative `urchade/gliner_multi_pii-v1`) is
   downloaded from the Hugging Face Hub on first run into a cache dir
   (`HF_HOME`), or you can pre-mount it. The NER pass is gated by `PII_NER`
   (default `true`) and is **fail-soft** — if the model can't be
   downloaded/loaded, the service logs a warning and runs on the deterministic
   passes alone instead of crashing.

5. **The resonance web** (`pii-core::resonance`, **opt-in** via `PII_RESONANCE`,
   score `0.8`): a single detector that replaces *all* of the above — no regex,
   no trie, no ONNX, no stages. It models ordinary **prose** once (the seen
   8-byte windows, a hashmap) and flags every span the prose model has never
   produced. PII is "not prose," so one pass catches structured IDs, random
   secrets (including formats nobody has invented yet), **and** names/addresses
   with no model to ship — at the precision the prose corpus buys: with the
   bundled seed it flags most prose on the benchmark corpus (Benchmarks below),
   so it is a net to tune on your own traffic rather than a drop-in detector
   (Limits). One register-hash + one memory load per byte — see
   **[`docs/RESONANCE.md`](docs/RESONANCE.md)** for the design and what it
   measures. Point `PII_RESONANCE_PROSE` at a representative corpus; with
   `PII_RESONANCE` off, behaviour is byte-identical to the prior release.

## Benchmarks

Measured on 2026-12-15 at commit `84347dc5ee4b`, in one ephemeral container (4 vCPUs of a 12th Gen Intel(R) Core(TM) i7-12700KF, 6,144 MB) with presidio-analyzer 2.2.366, spaCy 3.8.21 and `en_core_web_lg` installed from PyPI; every number's command, corpus, machine, date and raw output is in [`benchmarks/README.md`](benchmarks/README.md), the receipts under [`benchmarks/rerun/2026-12-15/`](benchmarks/rerun/2026-12-15/README.md).

On the 2,000-document synthetic corpus ([generator committed](benchmarks/presidio-h2h/gen_corpus.py), seed `20261111`), exact F1 over the types both systems support:

| Comparison | terredactal | Presidio |
|---|---:|---:|
| Deterministic tier against Presidio's defaults plus its four Australian recognizers (11 types, 6,686 gold spans) | **0.997** | 0.852 |
| Deterministic tier against Presidio's shipped defaults (7 types) | **0.998** | 0.778 |
| NER tier, names and places included (13 types) | **0.985** | 0.826 |
| Hand-written held-out sentences (244), PERSON / LOCATION F1 | **0.960 / 0.974** | 0.857 / 0.884 (spaCy) |

Speed and memory, same corpus, same container:

| | terredactal, deterministic tier | Presidio, shipped defaults | Presidio, patterns only |
|---|---:|---:|---:|
| Documents per second | **180,758** | 120.6 | 316.7 |
| Peak resident memory | **11 MB** | 801 MB | 156 MB |
| Cold start to first result | **0.011 s** | 1.399 s | 0.720 s |

1,499x the throughput, 73x the memory, 127x the cold start of Presidio's shipped configuration. The NER tier costs what its model costs: 7.6 documents a second in 1,187 MB against Presidio's spaCy arm at 112.2 in 779 MB and its transformers arm at 5.6 in 1,552 MB (300 documents, same session). The opt-in resonance web runs at 605.9 MB/s on one core against the deterministic tier's 63.4 MB/s on the same text; with its bundled prose seed on this corpus it finds 0.288 of the gold spans, 0.046 of its spans lie mostly inside them, and it redacts 2.8 characters for every gold character ([`docs/RESONANCE.md`](docs/RESONANCE.md)).

## Limits

- **GLiNER bias.** The NER pass inherits the model's training distribution: it misses novel, domain-specific and cross-lingual entities (Aboriginal names and place names, unusual address forms, non-English text, niche identifiers). Health, justice and Aboriginal-heritage data needs a human in the loop.
- **Where Presidio is ahead.** On news text and on some public-corpus samples Presidio's spaCy arm scores higher on places and on phone layouts (the [Limits page](docs/docs/limits.mdx) names them with their receipts). Where the GLiNER model's coverage is not enough, run [Presidio](https://github.com/microsoft/presidio) (Python, MIT) alongside or instead: its recognizer set is much wider (spaCy/transformers NER plus dozens of pattern recognizers and context enhancement), and the wire contract is endpoint-shaped, so a thin Presidio adapter that emits `{redacted_text, findings}` plugs in the same way.
- **The resonance web is a coarse flag with its bundled prose seed.** It is the fastest tier and the only one that needs no patterns, but on the benchmark corpus its default seed flags most prose (Benchmarks above): point `PII_RESONANCE_PROSE` at text like your traffic before relying on it.
- **The `pii` / `redact` / `presidio` crates on crates.io are toys** - single-regex demos, abandoned, or wrappers around nothing. `gline-rs` + a real GLiNER-PII model is the actual Rust-native option.
- **`gline-rs` is young** and its public API has moved between releases. Everything `gline-rs`-specific is isolated in `crates/pii-core/src/ner.rs`, behind the `ner` cargo feature and the `PII_NER` env flag - see the module docs there for the call sites to revisit on a bump.

## Run it

### Docker (build from source)

```bash
cp .env.example .env          # set PII_SVC_TOKEN; optionally PII_MODEL_ID / HF_TOKEN / PII_NER
docker compose up -d --build  # rust:1.86 builder -> debian-bookworm-slim runtime
docker compose logs -f pii-svc

curl http://127.0.0.1:7780/healthz
curl -s http://127.0.0.1:7780/redact -H 'content-type: application/json' \
     -d '{"text":"email jane.doe@example.com, TFN 123456782, call 0412 345 678"}' | jq
# with auth:  -H "authorization: Bearer $PII_SVC_TOKEN"
```

The compose service binds to `127.0.0.1:7780` — front it with a reverse proxy +
TLS before exposing it. The model cache lives in the `pii-model-cache` volume.

### Pre-built image (Docker Hub)

The release workflow (`.github/workflows/release.yml`) builds multi-arch images
(`linux/amd64` and `linux/arm64`) from this repository's `Dockerfile` and tags
them on `docker.io/webfold/terredactal` (`v0.1.1`, `0.1.1`, `0.1`, `0`, and
`latest` for the `v0.1.1` release).

For `v0.1.1` (`sha256:28ec68c35608e44eb7ce00b69b560c601075d59cc8ac9df6f9bfd25653e11575`),
the release workflow pushed keyless Sigstore/cosign OCI referrer bundles
(`application/vnd.dev.sigstore.bundle.v0.3+json`, certificate identity
`https://github.com/webfold-ai/terredactal/.github/workflows/release.yml@refs/tags/v0.1.1`)
and Buildx provenance/SBOM manifests; the workflow's standalone `attest SBOM`
step failed on that run, so no `actions/attest-sbom` attestation is attached.
An independent `cosign verify` receipt is not recorded in this repository —
identify and pin the image by its digest:

```bash
docker inspect --format '{{index .RepoDigests 0}}' docker.io/webfold/terredactal:v0.1.1
```

### Crates

The Rust crates (`pii-core`, `pii-client`, `sentryfold`) are published to the Webfold private Cargo registry, `freighter`, and not to crates.io: each manifest's `publish` list names that registry, which a consumer configures by that name in its own Cargo config. `pii-svc` and `corpusforge` are binaries and stay `publish = false`; they ship as the Docker image above.

### Kubernetes (Helm)

A production Helm chart lives in [`charts/pii-svc/`](charts/pii-svc/) — a
highly-available deployment exposed through the **Gateway API** (an `HTTPRoute`),
with an HPA, a PodDisruptionBudget, soft pod-anti-affinity, and hardened
pod-security defaults (non-root, read-only root FS, dropped capabilities).

```bash
# deterministic tier (no model) — fast, offline, trivially HA
helm install pii-svc charts/pii-svc -n pii --create-namespace \
  --set auth.token="$(openssl rand -hex 32)"

# expose it through your cluster Gateway
helm upgrade pii-svc charts/pii-svc -n pii \
  --set gateway.enabled=true \
  --set gateway.parentRefs[0].name=public-gateway \
  --set gateway.parentRefs[0].namespace=gateway-system \
  --set 'gateway.hostnames[0]=pii.example.com'
```

NER is **off by default** in the chart (the deterministic tier needs no model and
cold-starts fast); enable it with `--set config.ner.enabled=true` and budget the
startup probe for the first-boot model download. Full values + HA / NER guidance:
[`charts/pii-svc/README.md`](charts/pii-svc/README.md).

### Without Docker

```bash
cargo run -p pii-svc            # reads the same PII_* env vars; listens on 0.0.0.0:${PII_SVC_PORT:-7780}

# regex/checksum only, no ONNX, no model download:
PII_NER=false cargo run -p pii-svc
# ...or compile the NER pass out entirely:
cargo run -p pii-svc --no-default-features
```

> `ort` (pulled in by `gline-rs` when the `ner` feature is on) needs an ONNX
> Runtime shared library at run time; by default it downloads a prebuilt one at
> build time. Set `ORT_LIB_LOCATION` / `ORT_DYLIB_PATH` to vendor it. A
> `--no-default-features` build has no ONNX dependency at all.

### Batch & scan modes

`pii-svc` is also a CLI when invoked with a subcommand:

```bash
# redact a corpus through stdin (no HTTP round-trip)
cat notes.md | pii-svc --stdin > notes.redacted.md

# recursive scan — exits non-zero if any credential is found (CI gate)
pii-svc scan .
# path/to/file.rs:42  API_KEY  [SECRET]
# path/to/file.rs:88  EMAIL_ADDRESS
# scanned 128 files — 3 findings {"API_KEY": 1, "EMAIL_ADDRESS": 2}
# FAIL: 1 credential finding(s)
```

The `scan` mode has a similar purpose to trufflehog and gitleaks, with the same detectors as the
redact API; the workspace itself runs `pii-svc scan` in CI.

## Integrations

### Log pipelines

[`integrations/`](integrations/README.md) holds the pipeline configurations the project tests, each with
a committed proof script and output: [Vector](integrations/vector/README.md) (a `remap` transform) and
[Fluent Bit](integrations/fluent-bit/README.md) (a `lua` filter). Both fail closed: an event whose redaction
did not come back from `pii-svc` is never shipped unredacted.

### Rust SDK (`pii-client`)

```toml
[dependencies]
pii-client = { git = "https://github.com/webfold-ai/terredactal" }   # not on crates.io
```

```rust
let client = pii_client::Client::new("http://127.0.0.1:7780")?
    .with_token(std::env::var("PII_SVC_TOKEN").ok());
let resp = client.redact("email jane.doe@example.com").await?;
println!("{}", resp.redacted_text);
for f in &resp.findings {
    println!("{} [{}..{}] ({:.2})", f.entity_type, f.start, f.end, f.score);
}
```

See `crates/pii-client/` for the full API.

## Apps — local GUI + edge Worker

The same `pii-core` engine also ships as a **client app** and an **edge
Worker** — one Rust core, reused on every surface:

- **The Dioxus client app** (web · desktop · Android · iOS) that ran `pii-core` on the device was split out of this
  repository on 2026-09-27 and is built from its own repository. It used `pii-core`
  as a git dependency with `--no-default-features` (the pure-Rust passes, no model), so redaction ran entirely on the
  device.

- **[`worker/`](worker) — a [workers-rs](https://github.com/cloudflare/workers-rs)
  Cloudflare Worker.** It exposes the same `POST /redact` contract for programmatic clients
  (stateless, no-auth, open-CORS) and serves whatever static files are staged in `worker/public/`
  (the browser app's build, when you deploy one) from the edge.

```bash
cd worker && npx wrangler deploy      # host /redact at the edge (stage the web app's static build into public/ first)
```

The worker is its own cargo workspace (targets wasm32, builds with
`worker-build`), so it's `exclude`d from the service workspace and built by the
separate [`apps`](.github/workflows/apps.yml) CI workflow.

## Layout

```
Cargo.toml                      workspace root (resolver 2; members = crates/*)
crates/pii-core/                lib: regex+checksum, international IDs (intl), secrets, identity denylist, NER, resonance web, span-merge, hash, wire types
crates/pii-svc/                 bin: the axum HTTP server (GET /healthz, POST /redact, optional bearer auth)
crates/pii-client/              lib: async Rust SDK for the HTTP API
crates/sentryfold/              lib: prompt-injection rules + in-process PII/secret scan over LLM request text
crates/corpusforge/             bin: corpus-governance CLI (extract, scan, redact, ontology, corpus, AIBOM)
benchmarks/                     the benchmark index and receipts (start at benchmarks/README.md)
integrations/                   Vector and Fluent Bit configurations with their proofs
worker/                         Cloudflare Worker — POST /redact + static assets at the edge
openapi.yaml                    OpenAPI 3.1 spec for /healthz and /redact
Dockerfile                      multi-stage: rust:1.86 builder -> debian-bookworm-slim runtime
docker-compose.yml              the pii-svc service + pii-model-cache volume; 127.0.0.1:7780
.env.example                    env for compose
deny.toml                       cargo-deny — permissive licences only, vulnerabilities denied
deploy/                         example OpenTofu + Ansible for a single-VM deploy (placeholders only; see deploy/README.md)
charts/pii-svc/                 Helm chart — HA Kubernetes deploy via Gateway API (HTTPRoute), HPA, PDB
.github/workflows/              ci (fmt/clippy/test/deny), codeql, semgrep, release, scan, helm
```

### Env vars

| var | default | meaning |
|---|---|---|
| `PII_SVC_PORT` | `7780` | listen port |
| `PII_SVC_TOKEN` | *(unset)* | if set, `POST /redact` requires `Authorization: Bearer <token>` |
| `PII_REGEX` | `true` | run the deterministic regex+checksum pass |
| `PII_NER` | `true` | run the GLiNER-PII contextual NER pass (fail-soft if the model won't load) |
| `PII_RESONANCE` | `false` | run the resonance web ([`docs/RESONANCE.md`](docs/RESONANCE.md)) — the prose-membership detector (no model) |
| `PII_RESONANCE_PROSE` | *(bundled English)* | path to a representative prose corpus for the resonance model (the larger/closer to your traffic, the higher the precision) |
| `PII_IDENTITY` | `true` | run the identity-denylist pass (idle until `PII_IDENTITY_FILE` / `PII_IDENTITY_TERMS` is set) |
| `PII_IDENTITY_FILE` | *(unset)* | path to a newline-delimited identity-denylist file |
| `PII_IDENTITY_TERMS` | *(unset)* | inline `;`-separated identity-denylist terms |
| `PII_MODEL_ID` | `knowledgator/gliner-pii-base-v1.0` | HF Hub repo for the GLiNER-PII model |
| `PII_LABELS` | *(built-in PII set)* | comma-separated override of the NER entity labels |
| `PII_NER_THREADS` | *(`gline-rs` default, 4)* | ONNX Runtime threads for the NER pass |
| `HF_TOKEN` | *(unset)* | Hugging Face token (gated repos / rate limits) |
| `HF_HOME` | *(`hf-hub` default)* | model cache dir (the compose volume mounts `/var/cache/pii-model`) |
| `RUST_LOG` | `info` | `tracing` EnvFilter |
| `OTEL_EXPORTER_OTLP_ENDPOINT` | *(unset)* | OTLP/HTTP collector endpoint for span export |
| `OTEL_SERVICE_NAME` | `pii-svc` | resource `service.name` for exported spans |

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md). Security issues: see
[`SECURITY.md`](SECURITY.md) — please don't open a public issue.

## Licence and attribution

Apache-2.0, see [`LICENSE`](LICENSE) and [`NOTICE`](NOTICE). Permissive-only dependency posture, enforced by
[`deny.toml`](deny.toml); the full list with licences is in [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md)
(it flags one MPL-2.0 crate, `option-ext`, which is weak file-level copyleft). `gline-rs` and the default GLiNER-PII
model are Apache-2.0; Presidio (used only as a benchmark comparator) is MIT. Code that was vendored or ported from
other projects, and what is unverified, is in [`ATTRIBUTION.md`](ATTRIBUTION.md). Security reports:
[`SECURITY.md`](SECURITY.md). Contributing: [`CONTRIBUTING.md`](CONTRIBUTING.md).
