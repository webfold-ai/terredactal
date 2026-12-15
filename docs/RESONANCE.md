# The Resonance Web — one hashed lookup per byte, and what it measures

`pii-svc` ships an optional detector (`PII_RESONANCE=1`) that models ordinary prose once and flags
every span the prose corpus has never produced: one hash and one load per byte. On the benchmark
machine it runs at **606 MB/s on one core, 9.6x the deterministic
tier on the same text**. What it finds depends on the prose corpus it is given: with the bundled
English seed, 0.288 of the gold spans of the 2,000-document synthetic corpus at a
precision of 0.046; with a public-domain novel as the corpus, 0.409 at
0.100. This document explains the design. It assumes you know what regex,
tries, SIMD and a hashmap are; the point is to show where the speed comes from and what it costs.

The one-sentence version:

> Every other PII/secret scanner **searches** for patterns (regex DFAs, Aho-Corasick tries,
> SIMD prefilters, a neural NER). We don't search. We ask one question per byte — *"is this
> content something ordinary prose produces?"* — with **one hash and one memory load.** PII is
> the bytes where the answer is *no.*

---

## 1. The measurement

Rerun of 2026-12-15 ([`benchmarks/rerun/2026-12-15/`](../benchmarks/rerun/2026-12-15/README.md)), one container, the same
2,000-document synthetic corpus and gold spans for every row, the same `Engine::redact` call for both
terredactal tiers. Throughput is the median of in-process sweeps over the documents joined into one
683,517-byte text on one pinned core (1.7 and 15.8 ns per byte); the type-agnostic
scores are from [`benchmarks/presidio-h2h/resonance_score.py`](../benchmarks/presidio-h2h/resonance_score.py):
a gold span is found when a prediction covers at least half of it, a prediction is right when at least
half of its own characters lie inside gold spans.

| Detector (same text, same core) | MB/s | Found (recall) | Right (precision) | Hard-negative false positives | How it works |
|---|---:|---:|---:|---:|---|
| terredactal, deterministic tier | 63.4 | 1.000 on PHONE; exact F1 0.997 over its 11 types | 0.995 exact | 35 | regex + checksum, one DFA sweep |
| **resonance web, bundled English seed** | **605.9** | **0.288** | **0.046** | 1,601 | one bit array, one load/byte |
| resonance web, a public-domain novel as prose corpus | 285.0 | 0.409 | 0.100 | 2,166 | same, wider prose |
| Presidio 2.2.366, defaults + the four AU recognizers (whole corpus, 4 cores, for scale) | 0.040 | exact F1 0.852 over the 11 shared types | 0.830 exact | 561 | spaCy NER + pattern recognizers |

Read the table this way. The resonance web is the fast tier by a wide margin and it flags every kind
of span with one mechanism, names and identifiers alike (per-type recall is in the receipt). It is a
span finder, not a typer: everything it flags is `SECRET`. What it finds is a property of the prose
corpus. The bundled seed is a few hundred words, so nearly every window is unseen and whole sentences
come out as single spans: it touches 65% of the gold spans but redacts
2.8 characters for every gold character. A novel covers more
of ordinary English, so its spans are shorter and three times as many: more gold inside them (recall
0.288 to 0.409) and one in ten mostly PII instead of one in twenty
(0.046 to 0.100). Neither is a detector to run unattended on this
corpus; §12 says what tuning the corpus costs and what it buys.

## 2. The idea: invert the question

There are two classes in PII detection: **PII** (the positive class) and **everything else**
(prose, the negative class).

Everyone models the **positive** class. They enumerate what PII *looks like*:

- an SSN is `\d{3}-\d{2}-\d{4}` with valid ranges;
- an Anthropic key starts `sk-ant-` then 20+ base64 chars;
- an AWS key is `AKIA` + 16 chars;
- a name is whatever a GLiNER/spaCy transformer says is a name.

The positive class is **open-ended and forever growing.** Every provider invents a new key
format; every country a new ID scheme; names and addresses are fuzzy enough to need a neural
network. So the detector becomes a **growing zoo** of patterns plus a model — and it can never
be complete, because you cannot enumerate every secret format that will ever exist.

We model the **negative** class instead. We learn what ordinary **prose** looks like — which
is **bounded and stable**: English (or any language) produces a finite, recurring set of short
byte-windows. A PII value — a *specific* SSN, a *random* API key, a *particular* name — is
content prose has essentially never produced.

> **PII = "not prose."** The positive class is unbounded; prose is bounded. Model the bounded
> thing once, and the unbounded thing falls out as the leftover — no enumeration, no zoo.

This is why one detector catches structured IDs, random secrets, **and** names/addresses at
once: they are all just *content the prose model has never seen*. A neural NER learns "what a
name looks like" from labelled data; we get the same names for free, because a specific name
is unseen content — no labels, no training, no forward pass.

---

## 3. What everyone else does — the staged search pipeline

```
                 ┌──────────────────────────────────────────────┐
   text ─────────┤  re-read the whole text, once per matcher     ├────────┐
                 └──────────────────────────────────────────────┘        │
                    │           │            │              │             │
                    ▼           ▼            ▼              ▼             ▼
              regex pass   secret matcher  intl recognisers  ONNX NER   (merge)
              8 DFAs       Aho-Corasick    33 regex+checksum  a Transformer
              + memchr     trie + SIMD     + RegexSet         forward pass
              prefilters   prefilter       prefilter          per token
                    │           │            │              │             │
                    └───────────┴────────────┴──────────────┴─────────────┘
                                          spans
```

Each box is a **search**, and each box pays for being one:

- **regex** compiles each pattern into a DFA and scans — a *table load + a branch per byte*,
  per pattern (or one combined automaton with leftmost-longest semantics that lose overlaps).
- **Aho-Corasick** (the secret prefixes) is a *trie + failure links*: matching is a walk that
  takes **one dependent memory load per character of the key** (more on this in §7).
- **SIMD prefilters** (`memchr`, `RegexSet`, simdjson-style stage-1 scans) exist precisely to
  make the search *skip* boring bytes quickly — they are a patch over an expensive base
  operation.
- **the NER** is a neural network: thousands of multiply-adds (matmuls, attention) **per
  token** to recognise names/addresses, which is why the model-based tools sit at ~1 MB/s.

And it is **staged**: the text is read again for every family. The positive class is open, so
the pipeline only grows.

---

## 4. What we do — the one web

```
   prose corpus ──(built ONCE, before any request — the "rest state")──┐
                                                                        ▼
                                        seen-windows hashmap  (a flat bit array)

   request text ──> for each byte:  roll an 8-byte window
                                    ── hash it whole ──> 1 load ──> seen?
                                                          │
                                    a run of UNSEEN windows  =  a PII span
                                    ───────────────────────────────────────
                       ONE pass · ONE hash + ONE load per byte · data-independent
```

There is no pipeline, no per-family pass, no growing list. There is **one table** (the prose
windows) and **one operation per byte** (hash, load, test). The PII is wherever the read comes
back "unseen." A redacted copy is the same pass plus an `O(text)` rewrite that inserts
`[TYPE]` at each span; the figures in §1 are for this whole call, redaction included.

This is the textbook **hashmap win** — collapse a search to *one hash + one cache-friendly
probe* — applied not to "look up a value" but to "is this window in the prose set."

---

## 5. The per-byte data path

The entire hot loop, per byte:

```
   window  =  (window << 8) | byte           ; shift + or            (registers)
   slot    =  (window * 0x9E37…7C15) >> 38    ; 1 imul + 1 shr        (registers)
   word    =  table[slot >> 6]                ; 1 load
   seen    =  word & (1 << (slot & 63)) != 0  ; and + test
```

One multiply, one shift, one load, a couple of ALU ops: 1.7 ns per byte for the whole call on one pinned core of the benchmark machine (§1). The 8-byte
key is crunched entirely in registers and resolved with a *single* memory access — see §7 for
why that "single" is the whole game.

---

## 6. Why our hashmap is **not** Rust's `HashMap` (and is faster for *this*)

Rust's default `HashMap` is hashbrown / **SwissTable**: a general-purpose, key→value
associative container. It is brilliant — and almost all of its machinery is **dead weight for
membership**:

| SwissTable does | we need | because |
|---|---|---|
| store a **value** per key | nothing — one **bit** | it's a *set* (seen / not), the NB/idempotent merge |
| **probe** sequences + the 16-byte SIMD control-tag scan to resolve collisions | nothing | a Bloom-style bit array *accepts* collisions as a tunable false-"seen" rate |
| **grow / rehash** as it fills | nothing | the table is built **once** from prose and never mutated (the rest state) |
| **SipHash** (DoS-resistant, slow) | a 1-multiply hash | the *table* is built from trusted prose; request bytes are only *looked up*, never inserted — an attacker cannot flood our buckets, so there is no HashDoS surface to defend |

Strip all four and the "hashmap" becomes a **flat `[u64]` bit array + one multiply-shift
hash** — and it is *faster than SwissTable* precisely because it does less: no control-byte
scan, no probe loop, no value load, no branch on tombstones. SwissTable's famous SIMD trick is
there to make *probing* fast; we don't probe, so we don't need it.

```
   SwissTable lookup:  hash ─> group ─> [SIMD scan 16 ctrl bytes] ─> probe ─> load value
   our membership:     hash ─────────────────────────────────────────────> load 1 bit
```

This is the deepest point: the Rust ecosystem's "fast hashmap" is fast at the *general*
problem. We don't have the general problem. We have **one** problem (membership of a fixed
set), so we keep the one instruction that solves it.

---

## 7. Why no trie (Aho-Corasick / `trie-hard` / radix)

A trie answers "does this key exist" by walking **one node per character** — and each node is
a pointer to a different cache line, so a `k`-byte key is up to **`k` *dependent* memory
loads**, each a potential cache miss. Dependent means the CPU can't start load `i+1` until
load `i` returns; you eat the full latency `k` times.

```
   trie (8-byte key):   n0 ─►─ n1 ─►─ n2 ─►─ n3 ─►─ n4 ─►─ n5 ─►─ n6 ─►─ n7
                        └── up to 8 dependent loads, each a possible cache miss ──┘

   our hashmap:         ████████  ──(hash in registers)──►  table[h]
                        └────── 1 load ──────┘
```

The hashmap hashes all 8 bytes *in registers* and does **one** load; the measured gap between the
two tiers on the same text is in §1 (606 against 63 MB/s). The trie is the wrong shape for "is this known"
— and it's also solving the wrong problem (matching `N` *known* patterns), when our `N` is
infinite and unlistable.

Tries keep their crown where they actually win — **ordered / prefix / range** queries
(autocomplete, longest-prefix IP routing). Membership of a fixed set is not one of those.

---

## 8. Why no regex

Regex matches a **regular language** — a single-pass DFA with fixed state. Two problems for us:

1. **It's a search for a *known* pattern.** We have no pattern to search for. "Anything that
   isn't English prose" is the *complement of an open set* — there is no finite regex for it.
   You can write a regex for `sk-ant-…`; you cannot write one for "a secret from a provider
   that doesn't exist yet." The membership-against-prose read expresses the complement
   natively.
2. **It doesn't compose past lexing.** Regex = a regular language; the moment structure
   nests, you need a stack (a parser). The classic pipeline is *lexer (regex-shaped) → parser
   (stack-shaped)*, and SIMD/tries live in the **lexer** (simdjson's stage-1 structural scan,
   `logos`' DFA jump-table, Aho-Corasick keyword recognition). We are **neither** a lexer nor
   a parser — we don't tokenise and we don't build a tree. We do a *membership read*. There is
   no grammar, so there is nothing to parse.

---

## 9. Why SIMD doesn't help here (we're a different shape)

SIMD's job, everywhere it appears in this space — simdjson's structural-character scan,
`memchr`, SwissTable's control-byte scan, lol-html's `<`-scanner — is to make a *contiguous
scan* cheap: classify many **adjacent** bytes per instruction. It works because the data is
read in order and the decision is local.

Our read is a membership lookup, not a scan. Each byte's answer is "is *this window* in the prose set," resolved by
hashing to a **random** table slot. To vectorise it you would hash 8 windows at once (the
multiply vectorises fine) and then **gather** 8 bits from 8 unrelated addresses — and a
hardware gather over random addresses is micro-coded as ~8 serial loads, so it does **not**
parallelise the part that actually costs. Worse: the scalar out-of-order core *already*
overlaps those loads (1.7 ns per byte means the single load is mostly hidden), and a gather
would *serialise* them.

So, unlike the competitors, **SIMD is not headroom we're leaving on the table — the operation
isn't SIMD-shaped.** They *need* SIMD because their base op (a DFA transition, a trie hop, a
contiguous classify-scan) is expensive and contiguous; ours is one random-address load that
the pipeline already hides. The speed comes from doing *one* load per byte, not from vector
width — which also means there's no AVX2/AVX-512/NEON path to maintain and the number is the
same on any CPU.

---

## 10. Why no ONNX / neural NER

A GLiNER/transformer NER is a forward pass — embeddings, attention, feed-forward — **per
token**, thousands of FLOPs each, plus a model to ship and a runtime to load. It exists in the
zoo to catch the *fuzzy* classes (PERSON, ADDRESS) that no regex can.

We catch those classes **for free and without a model.** A specific name or address is
content the prose corpus has not seen — when the corpus is wide enough for ordinary prose to be
"seen": with the bundled seed the rerun finds 767 of the
2773 gold PERSON spans and 131 of the
939 LOCATION spans (§1), so this is the claim the prose corpus has to
earn. The "model" is a bit array built by counting n-grams over **unlabelled** prose — no GPU,
no training, no inference. One load per byte does what a Transformer did per token.

---

## 11. The real reason, in one number: **dependent memory accesses**

Big-O is a distraction here; `log n` is tiny. The thing that actually decides speed on a
modern CPU is **how many dependent memory accesses you do per byte**, because an L1 hit is
~1 ns and a main-memory miss is ~100 ns.

| detector | work per byte | dependent memory accesses |
|---|---|---|
| neural NER | thousands of FLOPs / token | weights streamed, many |
| regex DFA | state transition (table) + branch | ~1 table load + branch / byte, × patterns |
| Aho-Corasick trie | a node hop | up to `k` dependent loads / key |
| **resonance web** | 1 multiply, 1 shift, 1 bit-test | **1 load / byte, pipelined** |

1.7 ns per byte on one pinned core of the benchmark machine, and because consecutive windows
hash to unrelated slots the loads **pipeline** (the out-of-order core overlaps them) — so even
the one load is largely hidden. That is the entire 9.6× over the deterministic
tier on the same text — not a faster regex, but *the absence of regex*; not a faster trie, but
*one load instead of k*; not a faster NER, but *no NER.*

---

## 12. What it costs, honestly (the two frontiers)

- **Precision depends on prose coverage.** PII is "unseen by the prose model," so *genuinely
  novel prose* (a rare phrasing the model never saw) reads as unseen too — a false positive.
  The fix is data, not code: point `PII_RESONANCE_PROSE` at a corpus representative of your
  traffic (and/or raise `KGRAM`). On the synthetic corpus the bundled seed reaches a precision of
  0.046 and a public-domain novel 0.100 (§1). Speed (§11) does not move with this
  knob: it is data-independent.
- **It is the *detector*, not the *typer*.** The web finds *where* the PII is (and redacts it)
  in one pass; *which* type (EMAIL vs SSN vs SECRET) is a cheap secondary read of the flagged
  span, only on the few spans found. For redaction — the common case — the span is all you
  need.

For deployments that require exact, typed, pattern-validated output (e.g. "this is a
Luhn-valid card"), the default deterministic tier (§the regex passes) remains, and the
resonance web runs *alongside* it as the open-set net that catches everything the patterns
miss — including the secret format nobody has invented yet. `PII_RESONANCE` is opt-in; with it
off, behaviour is byte-identical to the prior release.

---

### Provenance

The detector is the **suffix-filtration membership read** — the data's own conditional
structure, the prose as the "rest state" certified once and each coordinate read against it.
The four-merge hashmap discipline (Set / Map / Accumulator / Graph, one `insert_with`, the
merge the only freedom) is vendored in `crates/pii-core/src/hash.rs`; the detector is in
`crates/pii-core/src/resonance.rs`. The numbers in §1 are the rerun of 2026-12-15
([`benchmarks/rerun/2026-12-15/`](../benchmarks/rerun/2026-12-15/README.md)), scored against the gold spans by
[`benchmarks/presidio-h2h/resonance_score.py`](../benchmarks/presidio-h2h/resonance_score.py).
