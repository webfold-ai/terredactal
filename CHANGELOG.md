# Changelog

All notable changes to this project are documented here. The format is loosely
based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/); the project
follows [Semantic Versioning](https://semver.org/) once it ships a tagged
release.

## [Unreleased]

### Changed

- **README truth pass and a reproducible benchmark index** (Orca item 542). The preview-build framing is gone
  from the README, `NOTICE`, `SECURITY.md` and the docs site; the benchmark numbers are re-measured at the head in
  one ephemeral container and receipted under `benchmarks/rerun/2026-12-15/` (machine, commands, raw output);
  `benchmarks/README.md` is the index that names, for every number, its command, corpus, machine, date and
  committed raw output. The deterministic tier scores exact F1 0.997 against Presidio 2.2.366's 0.852 on the
  2,000-document synthetic corpus (the 13 November figures, unchanged), at 180,758 against 120.6 documents a second
  with 11 MB against 801 MB of peak RSS and 0.011 s against 1.40 s cold start (1,499x, 73x, 127x). The resonance
  web, measured for the first time: 606 MB/s alone against the deterministic tier's 63 MB/s on one core, and with
  its bundled prose seed a coarse flag (29% of the gold spans found, 5% of its spans mostly inside them). Numbers
  without a receipt (the resonance note's competitor table and multipliers, two figures in the 0.1.0 entry below)
  are removed.
- **Integrations**: Fluent Bit 5.2.1 is tested, with a committed proof script and output (happy path, fail
  closed, wrong token); Vector gains a native-process proof at the head next to its container proof of
  2026-12-10; the Cribl note is removed (no in-pipeline HTTP call in its documented function set). A drafted
  Logstash configuration failed its proof in the lane's last container round (its `ruby` filter's `init`
  block, cut by Logstash's configuration parser at a regex literal) and is not shipped.
- **The copy-voice gate** (`work/bin/copy_voice_gate.py`, webfold's with this repository's refused framings) runs in
  CI over the README and the docs.
- **The docs site** gains a Benchmarks page; the Limits page states where Presidio is ahead; `worker/README.md`
  and `wrangler.toml` describe the repository as it is (the script that built the app which left this repository
  in September is removed); `deploy/README.md` and the corpusforge README no longer name sibling checkouts.

## [0.1.1] - 2026-12-10

The release whose image is built on the project's own build host, not by hosted CI.

### Added

- **A two-line quickstart** at the top of the README: `docker run` of the image, then one `curl`,
  with the response pasted from a real run.
- **The container image** `docker.io/webfold/terredactal` (`v0.1.1`, and `latest`), built from
  this repository's `Dockerfile` on the project's own build host. Registry publication is an
  owner-held step, so the image is built and tested before it is pushed.

### Changed

- **The release workflow scopes publish authority to the job that publishes.** `packages: write`,
  `id-token: write` and `attestations: write` moved from the workflow-level `permissions` block
  onto the `docker` job, which also carries `environment: release` so a human approves a publish.
  The workflow-level grant is `contents: read`; the release-notes job asks for
  `contents: write` itself.
- **The README's Docker Hub section** describes the image that exists, and the image name and
  signing identity now point at this repository rather than its former location.

### Removed

- **The crates.io publish job** from the release workflow. Every crate here sets
  `publish = false`; the job pushed with a long-lived `CARGO_REGISTRY_TOKEN` and hid a failed
  publish behind `|| echo skipped`. If a crate is ever published it returns as crates.io trusted
  publishing, not a stored token.

## [0.1.0] - 2026-11-27

First tagged release. Everything below is part of it.

### Added

- **`AU_ACN` recogniser** (`pii-core::detect`): nine digits with the ASIC check digit, reported only next to an ACN or
  company-number keyword (or a `Pty Ltd` style suffix), because one nine-digit number in ten passes the check by chance.
  The first rule (frozen before the held-out set was written) scored precision 1.000, recall 0.860 on it; a second tuning round
  raised recall on that set to 0.960 after its errors had been read, so that figure is not held-out
  (`benchmarks/presidio-h2h/results/acn/`).
- **`LOCATION` from the NER tier**, and PERSON layout cues (`pii-core::ner`): a name in a greeting, on a sign-off line or in
  a person-valued field (`Assignee:`, `Closed by`) is reported even where the model leaves it out. Measured against Presidio
  on hand-written and public sets in `benchmarks/presidio-h2h/` (README: "Names, places and the NER tier"). With the NER tier
  on, the 13 November 2026 subset run measured about 2 documents a second and 1.2 GB
  (`benchmarks/presidio-h2h/results/raw/`, `terredactal_ner_subset`); the pattern tier is unchanged.

### Changed

- **One-pass deterministic detection** (`pii-core::detect`) — the three separate
  detector passes (`regex_pass`, `secrets`, `intl`) are collapsed into a single
  sweep over the text. The pattern-shaped recognizers (email, phone, AU-IDs,
  credentials, ~30 international IDs) are compiled into **one DFA** — a single
  `(state, byte) → state` transition table — so advancing every pattern is one
  array GET per byte rather than a per-pattern matcher run D times; IP/card and a
  few group-repetition shapes are direct byte validators at their trigger bytes;
  the merge resolves overlaps. One pass, no SIMD.
- **Zero-dependency** — detection no longer depends on the `regex` crate (nor its
  `regex-automata` / `regex-syntax` / `aho-corasick` tree). Pattern shapes run on
  an in-tree regex-syntax engine (`pii-core::tmatch`, a prefiltered membership
  matcher with per-byte dispatch — no backtracking); IPv4/IPv6/card/AU-phone and
  the credential captures are direct byte validators feeding the existing
  checksums. Smaller WASM bundle for the local-first browser/worker builds, one
  fewer dependency to vet.
- **More precise phone detection** — recognizers are now *format-anchored*
  run* is no longer matched: the false-positive `PHONE_NUMBER` spans that were
  embedded substrings are gone while every genuine standalone match is kept; the
  same anchoring keeps SSN-shaped values from being mislabelled `AU_TFN`.

### Added

- `charts/pii-svc/` — Helm chart for a highly-available Kubernetes deployment:
  Gateway API (`HTTPRoute`) exposure, HorizontalPodAutoscaler, PodDisruptionBudget,
  soft pod-anti-affinity, and hardened pod-security defaults (non-root, read-only
  root FS, dropped capabilities). `.github/workflows/helm.yml` lints and renders it.
- International identifier detection (`pii-core::intl`) — ~30 locales, checksum-
  validated where a public algorithm exists (ISO 7064 / Verhoeff / Luhn / mod-11 /
  mod-97), context-gated where none does. IPv6 and US/E.164 phone added to the
  deterministic pass.
- The resonance web (`pii-core::resonance`, opt-in via `PII_RESONANCE`) — the
  prose-membership detector; see [`docs/RESONANCE.md`](docs/RESONANCE.md).
- `crates/pii-client` — async Rust SDK for the `/redact` HTTP API. Shares the
  wire types with `pii-core` so callers get the same `Finding` /
  `RedactResponse` shape the server emits.
- `CONTRIBUTING.md`, `SECURITY.md`, `CHANGELOG.md`, `CODE_OF_CONDUCT.md`.
- `openapi.yaml` — OpenAPI 3.1 spec for the `/healthz` and `/redact` endpoints.
- `.github/workflows/codeql.yml` — CodeQL static analysis (Rust + Actions).
- `.github/workflows/semgrep.yml` — Semgrep SAST with the Rust + secrets rule
  packs.
- `.github/workflows/release.yml` — tagged-release pipeline: multi-arch Docker
  image to GHCR, SBOM, cosign keyless signature, and `pii-client` publish to
  crates.io.
- `.github/workflows/scan.yml` — Trivy image scan + `pii-svc scan` self-check on
  the working tree.
- `.github/dependabot.yml` — weekly updates for Cargo, Docker, and GitHub
  Actions.
- Issue and pull-request templates.
- Tightened `deny.toml` — RustSec vulnerability and unmaintained crates are now
  denied (previously only yanked crates were).

### Changed

- README rewritten as a standalone introduction. The pademelon integration is
  now one section under "Integrations" rather than the framing of the whole
  project.
- README and `openapi.yaml` updated to document the international-ID coverage
  (`pii-core::intl`) and the Kubernetes / Helm deployment path.
