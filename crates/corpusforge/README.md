# corpusforge

![corpusforge social preview](assets/social-card.png)

One CLI for the corpus-governance pipeline: **extract → scan/redact → ontology → corpus → AIBOM**.

`scan` and `redact` are native and offline — they link [`pii-core`](https://github.com/webfold-ai/terredactal)
(deterministic regex/checksum PII, the trufflehog/rusty-hog-class secret detectors, and the operator
identity denylist; NER off). The extraction / ontology / corpus / AIBOM steps orchestrate the existing
tools, so this is the single entry point.

```text
corpusforge scan    <path>            find secrets + PII (offline); exit 2 if any found  (CI gate)
corpusforge redact  <in> [-o out]     replace every detected span with [ENTITY_TYPE]
corpusforge extract <args…>           → extract4llm (PDF/web/HF/AU-open-data → text)
corpusforge ontology <args…>          → the ontology tagger
corpusforge corpus  <in> <out> [--target F]   → normalize_selfdata.py (chunk → dedup → coreset)
corpusforge aibom   [-o out]          → AI-BOM / SBOM generator
corpusforge pipeline <src> <out>      extract → scan → redact → corpus → aibom, end to end
```

Identity terms for `scan`/`redact` come from `PII_IDENTITY_FILE` (one `term<TAB>ENTITY_TYPE` per
line) or `PII_IDENTITY_TERMS` (see `pii-core::identity`).

## Build

`corpusforge` is a workspace member of [`webfold-ai/terredactal`](https://github.com/webfold-ai/terredactal)
(`crates/corpusforge`) and depends on `pii-core` through the workspace, with `default-features = false`:
the deterministic passes only, no ONNX runtime and no model download.

```sh
cargo build --release -p corpusforge
PII_IDENTITY_FILE=identity.tsv ./target/release/corpusforge scan ./some/dir
```
