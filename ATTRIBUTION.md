# Attribution of priors and lifted code

Not legal advice. Findings about lifted or adapted code need review by counsel before publication.
Anything not verified is marked **UNVERIFIED**. Produced by a repository audit on 2026-11-29 from the source
comments and git history; it records what the files say, not what the authors intended.

| # | What | Source | Licence | How much was read or copied | Permission |
|---|------|--------|---------|-----------------------------|------------|
| 1 | `crates/pii-core/src/hash.rs` | "Vendored verbatim from the Sanguine framework" (`income/collapse_core/src/hash.rs`, `proof/Substrate/Algebra/HashTrinity.lean`), per its header. The same code now lives in `webfold-ai/apeiron` (`apeiron::map::hashtrinity`) | Same owner; the "Sanguine framework" repository is not identified by URL | **Verbatim copy** (per header) | Same owner; **UNVERIFIED** that every contributor to the source assigned rights |
| 2 | `crates/sentryfold/src/regex_lite.rs` | "ported verbatim from `sangsec::regex_lite`" (`github.com/webfold-ai/talon`, `src/regex_lite.rs`), ~260 lines | Check the licence of `webfold-ai/talon` (the repository is public) | **Verbatim port** (per header) | Same owner; **UNVERIFIED** |
| 3 | `crates/pii-core/src/merge.rs` | "ported from the `pademelon-pii-worker`" (a private product of the same owner) | Internal | Ported | Same owner; **UNVERIFIED** |
| 4 | `crates/pii-core/src/resonance.rs`, `ner_song.rs`, `csrc/song/*` | "ported from song's `Adapt.lean` (RE-PAIR) and `Predict.lean` (MKN)" and C inference code from the internal "song" project | Internal | Ported algorithms and C code; origin of the C code beyond the header comment **UNVERIFIED** | Same owner; **UNVERIFIED** |
| 5 | Algorithms: RE-PAIR (Larsson and Moffat, 1999), modified Kneser-Ney (Chen and Goodman, 1998), Luhn and national ID checksums (TFN, ABN, ACN, Medicare, IBAN, etc.), regex/NFA matching (`tmatch.rs`) | Published specifications | n/a | Reimplemented | n/a |
| 6 | Secret-detector shapes (provider key prefixes) | Public provider documentation and the style of trufflehog / gitleaks / rusty-hog rule sets | trufflehog is AGPL-3.0; gitleaks MIT; rusty-hog Apache-2.0 | Described as "similar purpose", not as derived. Whether any rule patterns were taken from those projects' rule files is **UNVERIFIED** | Counsel review recommended if patterns were taken from AGPL rules |
| 7 | NER model | `knowledgator/gliner-pii-base-v1.0` (Hugging Face), Apache-2.0 per `.env.example`; `gline-rs` crate | Apache-2.0 (not independently checked) | Downloaded at run time, not vendored | n/a |
| 8 | `models/smollm2-pii-merged/` (config and tokenizer files only) | A fine-tune of a SmolLM2 base model (Hugging Face) | Base model licence **UNVERIFIED** (believed Apache-2.0) | Config/tokenizer JSON only; no weights in the tree | **UNVERIFIED** |
| 9 | `benchmarks/presidio-h2h/` | Microsoft Presidio (MIT) used as comparator; public NER corpora named in its README are downloaded, never committed ("some licences forbid redistribution") | Presidio MIT; corpus licences vary | The committed corpora are synthetic or hand-written; `results/findings/*.gz` hold Presidio and terredactal outputs on them | Corpus licences **UNVERIFIED** for any text derived from public corpora |
| 10 | `crates/corpusforge/` (retired) | An older in-tree copy of the `webfold-ai/corpusforge` repository; removed in favour of a tag dependency on the canonical repository | Apache-2.0 | Same owner; duplicate | Retired - depend on `webfold-ai/corpusforge` by tag, never copy it |
| 11 | Cloudflare Worker (`worker/`) | Uses `workers-rs` (Apache-2.0 or MIT) | per crate | Dependency | n/a |

Dependencies and their licences: [`THIRD-PARTY-LICENSES.md`](THIRD-PARTY-LICENSES.md) (main workspace; the excluded
`worker/` workspace has its own `Cargo.lock` and is not covered: **UNVERIFIED**).
Vendored directories: none beyond the files above. Forks: none.
