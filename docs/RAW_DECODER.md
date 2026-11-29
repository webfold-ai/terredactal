# Raw-layout NER decoder

The `song-ner` feature and `PII_NER_BACKEND=song` configuration select the native Rust
decoder in `crates/pii-core/src/decoder.rs`. Their names remain compatible with existing
callers. No emitted C, C compiler, FFI library or external emitter is required.

`PII_SONG_MODEL`, `PII_SONG_LAYOUT` and `PII_SONG_TOKENIZER` retain their existing inputs:
the little-endian BF16/custom-quantized blob, numeric layout and Hugging Face tokenizer
JSON. The layout describes hidden width, layer count, query/KV head counts, head width,
feed-forward width, vocabulary, rotary base, normalization epsilon, tensor offsets and
the `NQ` directory. Packed widths 1 through 8 and BF16 are supported; invalid dimensions,
offsets, bit widths, token IDs and context lengths produce errors.

Each request owns its causal KV cache. Model weights are immutable and read into an
owned byte buffer. The decoder uses serial scalar arithmetic; `PII_SONG_THREADS` defaults
to 1 and other values produce an explicit configuration error. It does not claim the
emitter's SIMD/thread-pool throughput or identical floating-point reduction order. Model
weights occupy heap memory rather than a file-backed mapping. The context limit remains
8192 positions and the generative NER adapter retains its 512-token maximum and greedy,
lowest-index tie rule. It still tokenizes the ChatML prompt, stops at the SmolLM2 EOS or
completed JSON, and parses/locates entities against the original input text.

Apeiron `f5230efbe73aab6c89d83ebf23a531775b35c111` has an Apache-2.0 `LICENSE`. Its
`Engine::open`/`Engine::from_bytes` interfaces read GGUF with named tensors and its fixed
point kernels have a different numerical contract. This backend retains the raw model
format through its native implementation; it does not assert an Apeiron raw-layout
loader exists or require conversion to a different model format.

The `decoder_probe` example emits numerical results for synthetic fixture comparisons.
Tests exercise the table callback order, compression/probability contracts, malformed
models, packed block decoding, rotary positions, request isolation and an original tiny
model that emits an entity through the actual tokenizer/generative NER adapter. A tiny
synthetic model does not establish production model quality or throughput.
