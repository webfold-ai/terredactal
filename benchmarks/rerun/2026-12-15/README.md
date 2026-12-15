# Rerun 2026-12-15: terredactal against Microsoft Presidio at the merged head

Orca item 542. One ephemeral container, one script ([`rerun.sh`](rerun.sh)), every run in order. The [benchmark index](../../README.md) quotes these files; every row is in them. Measured at `84347dc5ee4b36ed5c17ab2be9fceb6f1e5851b2` (main `2397da6b` plus the harness: a `resonance` arm in the head-to-head example, a type-agnostic scorer and a speed-table row; no library change).

## Result

| Measure | terredactal | Presidio 2.2.366 | Ratio |
|---|---:|---:|---:|
| Accuracy, 11 shared types over the 2,000 synthetic documents (6,686 gold spans): exact F1 | **0.997** | 0.852 (defaults + AU) | - |
| Accuracy, 7 shared types (5,146 gold spans): exact F1 | **0.998** | 0.778 (shipped defaults) | - |
| Accuracy, 11 shared types, pattern recognizers only on both sides: exact F1 | **0.997** | 0.855 | - |
| Throughput, 2,000 documents, in-process sweeps: documents per second (deterministic tier) | **180,758** | 120.6 (shipped defaults) | 1,499x |
| Peak resident memory, one sweep (deterministic tier) | **11 MB** | 801 MB | 73x |
| Cold start, spawn to first result, median of 5 (deterministic tier) | **0.011 s** | 1.399 s | 127x |
| Test suite, `cargo test --workspace --all-features` | 164 passed, 0 failed, 1 ignored | - | - |

The ratios are the two figures beside them, divided (180,758 / 120.6, 801 / 11, 1.399 / 0.011).

With the GLiNER-PII NER tier on, on the same first 300 documents for every row (`perf.md`, "subset"): terredactal 7.6 documents a second (3.8 per CPU-second), 1,187 MB, 1.45 s cold start; Presidio's spaCy arm 112.2 documents a second, 779 MB, 1.44 s; Presidio's transformers arm 5.6 documents a second, 1,552 MB, 4.77 s. The deterministic tier on the same 300 documents: 107,162 documents a second, 11 MB, 0.012 s.

## Machine

An ephemeral unprivileged LXC container (Debian GNU/Linux 13 (trixie)), 4 vCPUs (cpulimit 4, cpuunits 20; host cpuset 0,7,11,16) of a 12th Gen Intel(R) Core(TM) i7-12700KF, 6,144 MB memory, rustc 1.100.1, Python 3.13.5. Started 2026-12-15T02:58:35Z. presidio-analyzer and presidio-anonymizer 2.2.366, spaCy 3.8.21 with `en_core_web_lg` 3.8.0, tldextract 5.4.0; for the transformers arm torch 2.15.0 (CPU) and transformers 4.57.6. The full line is in [`machine.txt`](machine.txt), with the binaries' sha256; the complete package list in `pip-freeze.txt`.

## Commands

```sh
python3 gen_corpus.py --self-test && python3 gen_corpus.py --out <scratch> && sha256sum -c CHECKSUMS
cargo build --release --locked -p pii-svc --no-default-features --example presidio_h2h
presidio_h2h --corpus corpus/corpus.jsonl --arm det --sweeps 5 --out terredactal_det.findings.jsonl
presidio_h2h --corpus corpus/corpus.jsonl --arm resonance --sweeps 5 --out terredactal_resonance.findings.jsonl
python3 rss_run.py <venv>/bin/python -I run_presidio.py --corpus corpus/corpus.jsonl --arm default --sweeps 3 --out presidio_default.findings.gz
python3 rss_run.py <venv>/bin/python -I run_presidio.py --corpus corpus/corpus.jsonl --arm au --sweeps 3 --out presidio_au.findings.gz
python3 rss_run.py <venv>/bin/python -I run_presidio.py --corpus corpus/corpus.jsonl --arm patterns --sweeps 3 --out presidio_patterns.findings.gz
python3 rss_run.py <any of the four> --sweeps 1          # peak RSS; and --first-only, five times: cold start
taskset -c 0 presidio_h2h --corpus corpus_one.jsonl --arm det --sweeps 20        # one pinned core, one concatenated text
taskset -c 0 presidio_h2h --corpus corpus_one.jsonl --arm resonance --sweeps 20
python3 score.py --gold corpus/gold.jsonl --corpus corpus/corpus.jsonl --inventory inventory.json --run ... --pair ...
python3 resonance_score.py --gold corpus/gold.jsonl --corpus corpus/corpus.jsonl --findings terredactal_resonance.findings.jsonl ...
python3 perf.py raw
cargo test --workspace --all-features; cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings      # on the branch and on main
cargo build --release --locked -p pii-svc --example presidio_h2h          # the NER tier (GLiNER-PII: 673,414,206 bytes into HF_HOME)
presidio_h2h --corpus corpus/corpus.jsonl --arm ner --sweeps 0 --out terredactal_ner.findings.jsonl   # and the subset, handset, mailset and ACN runs
integrations/fluent-bit/run-proof.sh; integrations/logstash/run-proof.sh; integrations/vector/run-proof-native.sh
```

`rerun.sh` is the whole round in the order it ran, pinned after the round (at the independent review's finding) to the commit, the toolchain, the package versions and the download digests the round used - `machine.txt`, `pip-freeze.txt` and `run.log` record them; the round itself cloned the branch head, then at `84347dc5ee4b`. The digest checks for the Fluent Bit package, the Vector tarball and the Logstash image come from their publishers' metadata of that day; the round recorded their sizes, which match. `run.log` is the console, with every exit line.

## Files

| Path | Contents |
|---|---|
| `README.md` | this index |
| `rerun.sh` | the script of the round |
| `machine.txt`, `cpu-model.txt`, `pip-freeze.txt`, `pip-freeze-stage1.txt`, `harness-sha256.txt`, `corpus-checksums.txt` | the machine line, the CPU, the Python packages (before and after torch), the sha256 of the harness scripts and of the corpus files |
| `run.log`, `tests.log`, `fmt.log`, `clippy.log`, `clippy-main.log`, `clippy-branch-summaries.txt`, `clippy-main-summaries.txt` | the console, the test run, the format check, clippy on the branch and on main |
| `results.md`, `results.json`, `results-ner.md`, `results-ner.json` | the scored tables (deterministic tier against the three Presidio arms; the NER tier against two) |
| `perf.md`, `raw/` | the speed and memory table and every timing file behind it (`*.stats` sweeps, `*.time` process wall and RSS, `rss_*.err` peak-RSS runs, `first_*.err` cold starts, `pinned_*` single-core sweeps) |
| `findings/` | every findings file that was scored: terredactal det, NER and resonance; Presidio default, AU and patterns over the corpus; the hand-written sets |
| `resonance.md`, `resonance.json`, `resonance-novel.md`, `resonance-novel.json` | the resonance web, type-agnostic scores |
| `handset/`, `acn/` | the hand-written-set reports with their error lists |
| `inventory.json`, `readme-example-det.json`, `readme-example-ner.json`, `ner-first-start.err`, `hf-cache-size.txt` | Presidio's supported types per arm, the README example's output through the built service, the NER tier's first start with the model download, the model's size on disk |
| `integrations-r7/` | the integration proofs of round 7: the Fluent Bit and Vector transcripts with their run directories, the Logstash failure's error lines, that container's machine line |

## What moved against the receipts this rerun replaces

The 11 to 13 November 2026 tables (`../presidio-h2h/results/`) were measured on a shared virtual machine (other builds running; "Intel Xeon @ 2.30GHz") with detector commits `f7a5ee3` and `99ba617`. This rerun is at `84347dc5ee4b` on a quiet 4-vCPU container of a 12th Gen Intel(R) Core(TM) i7-12700KF:

- **Accuracy did not move.** Every headline and per-type figure of the deterministic tier and of the NER tier is identical to 13 November (`results.md`, `results-ner.md`, `handset/`, `acn/`).
- **Presidio is faster here**: 120.6 documents a second for the shipped defaults against 80 in November, 117.7 against 77 with the AU recognizers, 316.7 against 235 for patterns only; cold start 1.40 s against 2.20 s. Peak memory 801 MB against 781 MB.
- **terredactal's deterministic tier is faster here too**: 180,758 documents a second against 110,200; 11 MB against 13 MB; cold start 0.011 s against 0.016 s.
- **The ratios therefore moved**: throughput 1,499x against 1,378x; memory 73x against 60x; cold start 127x against 138x.
- **The NER tier**: 7.6 documents a second against 1.9 in November, when the machine carried a load average of 8 to 15 on 4 cores; 1,187 MB against 1,167 MB; cold start 1.45 s against 3.0 s. Presidio's transformers arm 5.6 documents a second against 3.4.
- **First start with the model download**: 17.8 s for 673,414,206 bytes.

## Gates in the same container

- `cargo test --workspace --all-features`: 164 passed, 0 failed, 1 ignored (`tests.log`).
- `cargo fmt --all -- --check`: exit 0 (`fmt.log`).
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: 22 error lines on the branch and 22 on main, the same 28 locations on both (identical): the `song-ner` feature's `crates/pii-core/src/ner_song.rs`, which this branch does not touch (`clippy.log`, `clippy-main.log`). The CI job on `main` fails the same way.

## Limits

- One container, one run per measurement; the medians are of 3 sweeps (Presidio), 5 (terredactal) or 20 (the pinned single-text runs), and not of repeated whole runs. The host cpuset of the container was 0,7,11,16 on a hybrid processor; absolute rates move with the cores the host assigns, as the five earlier containers of this lane showed (177,177 documents a second for the deterministic tier and 115.9 for Presidio's defaults on host cpuset 4,15,16,18, 175,128 documents a second for the deterministic tier and 122.0 for Presidio's defaults on host cpuset 13,14,18,19, 180,526 documents a second for the deterministic tier and 121.9 for Presidio's defaults on host cpuset 7,8,10,11, 161,643 documents a second for the deterministic tier and 109.8 for Presidio's defaults on host cpuset 4,11,18,19, 173,965 documents a second for the deterministic tier and 119.7 for Presidio's defaults on host cpuset 2,4,6,17; `earlier-containers/`), while every accuracy figure was identical in all six. The ratio between the two moved with them (1,435x to 1,529x); it is stated for this container only.
- `docs per CPU-second` for the deterministic tier reads as a clock artefact (its sweeps are 11 ms, at the process CPU clock's 10 ms granularity); the wall-clock figure is the one to read.
- Cold start is spawn to first result through `rss_run.py`; for Presidio it includes the Python imports and the spaCy model load, for terredactal the regex table compile (the resonance-only arm, with no tables to compile, starts in 0.002 s).
- The corpus is synthetic (`../presidio-h2h/README.md`, "What the corpus is"); the public-corpus samples scored on 2026-11-13 stay report-only there.
- The integration proofs ran in a second container (round 7) as native processes against the service built from this commit; the Vector proof of 2026-12-10 ran the published image in containers and stands as the receipt for that image.
- One line of `run.log` (this round's console, in its integration section, which round 7 supersedes) is reproduced with the last component of Logstash's JRuby version string masked: the exposure scan reads that dotted number as a private address. Nothing else in the file was changed.

### The integration proofs (round 7, a second container)

The three integration proofs ran in a second ephemeral container on 2026-12-15 at `c841d8fba70`, the branch head that round cloned (the same library, harness and service binary as this round - sha256 `cb48951f...` in both machine lines - plus that commit's two integration fixes), from `r7-int.sh` (the same shape as this round: toolchain, clone, `pii-svc` built `--no-default-features`, Fluent Bit 5.2.1 from its release package, Vector 0.63.0 from its release tarball, Logstash 9.5.7 unpacked from its Docker Hub image). Its machine line is `integrations-r7/machine.txt`. The benchmark rows above are this round's and were not touched by that one.

#### Fluent Bit 5.2.1 - passed

Exit code 0. Transcript: `integrations-r7/fluent-bit-proof.txt`; run directory: `integrations-r7/fluent-bit-run/` (the sink output, the service log, the filter's decision log). The committed configuration and filter are [`integrations/fluent-bit/`](../../../integrations/fluent-bit/).

```text
host: 4 cpus, 6144 MB RAM, load 4.16 3.73 2.85
fluent-bit --version: Fluent Bit v5.2.1
pii-svc binary: <workdir>/pii-svc-det (sha256 cb48951fc5e40f30...)

== 1. happy path
timing: pii-svc healthy 4ms after it started; 9 events in the sink 3009ms after Fluent Bit started

== 2. fail closed: pii-svc stopped while Fluent Bit keeps running
PASS  sink output unchanged: 9 lines, expected 9
PASS  appended line absent from the sink output
PASS  Fluent Bit still running

== 3. wrong token: pii-svc refuses, nothing may reach the sink
what pii-svc answers that token, asked directly:
unauthorized  -> HTTP 401
PASS  sink output is empty (0 lines)
PASS  Fluent Bit still running
Fluent Bit log lines (tail):
[2026/12/15 04:26:17.598] [ info] [input:tail:tail.0] db: delete unmonitored stale inodes from the database: count=0
[2026/12/15 04:26:17.603] [ info] [sp] stream processor started
[2026/12/15 04:26:17.603] [ info] [engine] Shutdown Grace Period=5, Shutdown Input Grace Period=2
[2026/12/15 04:26:17.603] [ info] [output:file:file.0] worker #0 started
[2026/12/15 04:26:17.638] [ info] [input:tail:tail.0] inotify_fs_add(): inode=1076743 watch_fd=1 name=<repo>/integrations/fluent-bit/.proof/in/app.jsonl

== diff against expected.out
identical: 9 lines match expected.out

wall time: 34916ms; failures: 0
run artifacts: <repo>/integrations/fluent-bit/.proof
```

#### Vector 0.63.0 (native processes) - passed

Exit code 0. Transcript: `integrations-r7/vector-native-proof.txt`; run directory: `integrations-r7/vector-native-run/`. `vector.toml` ran as committed, its `/vector/in` and `/vector/data` real directories emptied per run.

```text
vector.toml paths: /vector/in and /vector/data are real directories for this proof
host: 4 cpus, 6144 MB RAM, 6003 MB available, load 2.64 3.36 2.76
pii-svc binary: <workdir>/pii-svc-det sha256:cb48951fc5e40f30a5d9c2ce8cdef122843e05d3945f6cb813701f20a2384aae
vector  binary: <workdir>/vector/vector-x86_64-unknown-linux-musl/bin/vector sha256:075368b3b7bce5c14b4094fb5f2a67febaa7b86ffb173191aa67501ee8e72884
vector  --version: vector 0.63.0 (x86_64-unknown-linux-musl 62db166 2026-11-30 17:46:15.711340771)

== 1. happy path
timing: pii-svc healthy 4ms after it started; 9 events in the sink 206ms after Vector started

== 2. fail closed: pii-svc stopped while Vector keeps running
PASS  sink output unchanged: 9 lines, expected 9
PASS  appended line absent from the sink output
PASS  appended line is in the dead-letter file (1 line there)
PASS  dead-letter copy carries the drop reason
PASS  Vector still running
dead-letter line as written:
{"file":"/vector/in/app.log","host":"<host>","message":"2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down","metadata":{"dropped":{"component_id":"redact","component_kind":"transform","component_type":"remap","message":"pii-svc call failed: function call error for \"http_request\" at (977:1116): HTTP request failed: Request failed after 3 retries (url: http://127.0.0.1:7780/redact, method: POST, headers: { \"Authorization\": \"***\", \"Content-Type\": \"application/json\" })","reason":"abort"}},"source_type":"file","timestamp":"2026-12-15T04:26:55.089050491Z"}

== 3. wrong token: pii-svc refuses, nothing may reach the sink
PASS  sink output is empty (0 lines); all 9 events went to the dead-letter file
PASS  exactly 9 events in the dead-letter file
PASS  dead-letter copies say the answer was not pii-svc's JSON
PASS  Vector still running
what pii-svc answers that token, asked directly:
unauthorized  -> HTTP 401

== 4. onward: the README's http sink, received by a loopback that checks the bearer token
PASS  receiver got all 9 events (9 lines)
PASS  every received event carries the bearer token (9 of 9)
PASS  received messages are the redacted messages
PASS  nothing dead-lettered
one received event as written (token masked):
{"authorization":"Bearer <token>","file":"/vector/in/app.log","host":"<host>","message":"2026-12-10T03:00:00Z INFO  auth login ok user=[EMAIL_ADDRESS] via=web","path":"/v1/logs","source_type":"file","timestamp":"2026-12-15T04:27:02.647103556Z"}

== diff against expected.out
identical: 9 lines match expected.out

wall time: 14982ms; failures: 0
run artifacts: <repo>/integrations/vector/.proof-native
```

#### Logstash 9.5.7 - failed; the integration is removed

Exit code 1 in every step: Logstash's configuration parser cut the `ruby` filter's `init` block at a regex literal (`(ruby filter init):5: unterminated regexp meets end of file`), so the pipeline never started. This was the last container round of the lane, so the configuration was removed rather than shipped unproven (`integrations/logstash/` is gone; the integration index says so). The failure's error lines: `integrations-r7/logstash-failure.txt`.

```text
host: 4 cpus, 6144 MB RAM, load 2.56 3.38 2.76
logstash home: <logstash home> (logstash 9.5.7)
== 1. happy path
[2026-12-15T04:26:44,358][ERROR][logstash.filters.ruby    ][main] error in register {message: "(ruby filter init):5: unterminated regexp meets end of file", exception: SyntaxError, backtrace: ["org/jruby/RubyKernel.java:1272:in 'eval'", "<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:62:in 'register'", "org/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'", "org/jruby/RubyArray.java:2097:in 'each'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'"]}
[2026-12-15T04:26:44,360][ERROR][logstash.javapipeline    ][main] Pipeline error {pipeline_id: "main", exception: "RuntimeError", error: "unexpected error: (ruby filter init):5: unterminated regexp meets end of file", stacktrace: "<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:71:in 'register'\norg/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'\norg/jruby/RubyArray.java:2097:in 'each'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'", cause: {exception: "SyntaxError", error: "(ruby filter init):5: unterminated regexp meets end of file", stacktrace: "org/jruby/RubyKernel.java:1272:in 'eval'\n<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:62:in 'register'\norg/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'\norg/jruby/RubyArray.java:2097:in 'each'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'"}, "pipeline.sources" => ["<repo>/integrations/logstash/pipeline.conf"], thread: "#<Thread:0x7974ff6b <logstash home>/logstash-core/lib/logstash/java_pipeline.rb:149 run>"}
[2026-12-15T04:26:44,370][ERROR][logstash.agent           ] Failed to execute action {id: :main, action_type: LogStash::ConvergeResult::FailedAction, message: "Could not execute action: PipelineAction::Create<main>, action_result: false", backtrace: nil}
[2026-12-15T04:26:44,376][INFO ][logstash.runner          ] Logstash shut down.
FAIL  fewer than 9 events in the output file after 120s
== 2. fail closed: pii-svc stopped while Logstash keeps running
[2026-12-15T04:26:44,358][ERROR][logstash.filters.ruby    ][main] error in register {message: "(ruby filter init):5: unterminated regexp meets end of file", exception: SyntaxError, backtrace: ["org/jruby/RubyKernel.java:1272:in 'eval'", "<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:62:in 'register'", "org/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'", "org/jruby/RubyArray.java:2097:in 'each'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'"]}
[2026-12-15T04:26:44,360][ERROR][logstash.javapipeline    ][main] Pipeline error {pipeline_id: "main", exception: "RuntimeError", error: "unexpected error: (ruby filter init):5: unterminated regexp meets end of file", stacktrace: "<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:71:in 'register'\norg/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'\norg/jruby/RubyArray.java:2097:in 'each'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'", cause: {exception: "SyntaxError", error: "(ruby filter init):5: unterminated regexp meets end of file", stacktrace: "org/jruby/RubyKernel.java:1272:in 'eval'\n<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:62:in 'register'\norg/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'\norg/jruby/RubyArray.java:2097:in 'each'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'"}, "pipeline.sources" => ["<repo>/integrations/logstash/pipeline.conf"], thread: "#<Thread:0x7974ff6b <logstash home>/logstash-core/lib/logstash/java_pipeline.rb:149 run>"}
[2026-12-15T04:26:44,370][ERROR][logstash.agent           ] Failed to execute action {id: :main, action_type: LogStash::ConvergeResult::FailedAction, message: "Could not execute action: PipelineAction::Create<main>, action_result: false", backtrace: nil}
[2026-12-15T04:26:44,376][INFO ][logstash.runner          ] Logstash shut down.
FAIL  the appended line never reached the dead-letter file
== 3. wrong token: pii-svc refuses, nothing may reach the output
[2026-12-15T04:26:50,272][ERROR][logstash.filters.ruby    ][main] error in register {message: "(ruby filter init):5: unterminated regexp meets end of file", exception: SyntaxError, backtrace: ["org/jruby/RubyKernel.java:1272:in 'eval'", "<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:62:in 'register'", "org/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'", "org/jruby/RubyArray.java:2097:in 'each'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'", "<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'"]}
[2026-12-15T04:26:50,273][ERROR][logstash.javapipeline    ][main] Pipeline error {pipeline_id: "main", exception: "RuntimeError", error: "unexpected error: (ruby filter init):5: unterminated regexp meets end of file", stacktrace: "<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:71:in 'register'\norg/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'\norg/jruby/RubyArray.java:2097:in 'each'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'", cause: {exception: "SyntaxError", error: "(ruby filter init):5: unterminated regexp meets end of file", stacktrace: "org/jruby/RubyKernel.java:1272:in 'eval'\n<logstash home>/vendor/bundle/jruby/3.4.0/gems/logstash-filter-ruby-3.1.8/lib/logstash/filters/ruby.rb:62:in 'register'\norg/logstash/config/ir/compiler/AbstractFilterDelegatorExt.java:75:in 'register'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:254:in 'block in register_plugins'\norg/jruby/RubyArray.java:2097:in 'each'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:253:in 'register_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:658:in 'maybe_setup_out_plugins'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:266:in 'start_workers'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:207:in 'run'\n<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:159:in 'block in start'"}, "pipeline.sources" => ["<repo>/integrations/logstash/pipeline.conf"], thread: "#<Thread:0x6dd5b10f <logstash home>/logstash-core/lib/logstash/java_pipeline.rb:149 run>"}
[2026-12-15T04:26:50,284][ERROR][logstash.agent           ] Failed to execute action {id: :main, action_type: LogStash::ConvergeResult::FailedAction, message: "Could not execute action: PipelineAction::Create<main>, action_result: false", backtrace: nil}
[2026-12-15T04:26:50,288][INFO ][logstash.runner          ] Logstash shut down.
FAIL  fewer than 9 events in the dead-letter file after 120s
== diff against expected.out
wall time: 12118ms; failures: 4
```
