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

`rerun.sh` is the whole round in the order it ran; `run.log` is its console, with every exit line.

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
| `integrations/` | the integration proofs: transcripts, run directories, the Logstash image's configuration |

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
- The integration proofs ran the shippers as native processes against the service built from this commit; the Vector proof of 2026-12-10 ran the published image in containers and stands as the receipt for that image.

#### Fluent Bit 5.2.1

Exit code 1. Transcript: `integrations/fluent-bit-proof.txt`; run directory: `integrations/fluent-bit-run/` (the sink output, the dead-letter file, the service log).

```text
host: 4 cpus, 6144 MB RAM, load 3.42 2.96 2.61
fluent-bit --version: Fluent Bit v5.2.1
pii-svc binary: pii-svc, built from this repository (sha256 cb48951fc5e40f30...)

== 1. happy path
FAIL  fewer than 9 events in the sink after 60s
the lua filter's decisions (lua.log), first lines:
2026-12-15T03:18:55Z load: io=table io.popen=function io.open=function os.getenv=function os.tmpname=function os.date=function
2026-12-15T03:18:55Z load: curl: curl 8.14.1 (x86_64-pc-linux-gnu) libcurl/8.14.1 OpenSSL/3.5.10 zlib/1.3.1 brotli/1.1.0 zstd/1.5.7 libidn2/2.3.8 libpsl/0.21.2 libssh2/1.11.1 nghttp2/1.64.0 nghttp3/1.8.0 librtmp/2.3 OpenLDAP/2.6.10 close=true
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
2026-12-15T03:18:55Z drop: the answer is not a RedactResponse; it was: expected JSON body { "text": "..." }
Fluent Bit's own log (tail):
[2026/12/15 03:18:55.715] [ info] [fluent bit] version=5.2.1, commit=, pid=21866
[2026/12/15 03:18:55.715] [ info] [storage] ver=1.5.5, type=memory, sync=normal, checksum=off, max_chunks_up=128
[2026/12/15 03:18:55.715] [ info] [simd    ] SSE2
[2026/12/15 03:18:55.715] [ info] [cmetrics] version=2.3.1
[2026/12/15 03:18:55.715] [ info] [ctraces ] version=0.8.0
[2026/12/15 03:18:55.716] [ info] [input:tail:tail.0] initializing
[2026/12/15 03:18:55.716] [ info] [input:tail:tail.0] storage_strategy='memory' (memory only)
[2026/12/15 03:18:55.774] [ info] [input:tail:tail.0] db: delete unmonitored stale inodes from the database: count=0
[2026/12/15 03:18:55.782] [ info] [sp] stream processor started
[2026/12/15 03:18:55.782] [ info] [engine] Shutdown Grace Period=5, Shutdown Input Grace Period=2
[2026/12/15 03:18:55.782] [ info] [output:file:file.0] worker #0 started
[2026/12/15 03:18:55.816] [ info] [input:tail:tail.0] inotify_fs_add(): inode=436927 watch_fd=1 name=<workdir>

== 2. fail closed: pii-svc stopped while Fluent Bit keeps running
FAIL  sink output unchanged: 0 lines, expected 9
PASS  appended line absent from the sink output
PASS  Fluent Bit still running

== 3. wrong token: pii-svc refuses, nothing may reach the sink
what pii-svc answers that token, asked directly:
unauthorized  -> HTTP 401
PASS  sink output is empty (0 lines)
PASS  Fluent Bit still running
Fluent Bit log lines (tail):
[2026/12/15 03:20:06.617] [ info] [input:tail:tail.0] db: delete unmonitored stale inodes from the database: count=0
[2026/12/15 03:20:06.623] [ info] [sp] stream processor started
[2026/12/15 03:20:06.623] [ info] [engine] Shutdown Grace Period=5, Shutdown Input Grace Period=2
[2026/12/15 03:20:06.623] [ info] [output:file:file.0] worker #0 started
[2026/12/15 03:20:06.663] [ info] [input:tail:tail.0] inotify_fs_add(): inode=436927 watch_fd=1 name=<workdir>

== diff against expected.out
DIFFERENT: see <workdir>
--- expected.out	2026-12-15 03:04:19.611469814 +0000
+++ <workdir>	2026-12-15 03:20:27.547904428 +0000
@@ -1,9 +0,0 @@
-{"message":"2026-12-10T03:00:00Z INFO  auth login ok user=[EMAIL_ADDRESS] via=web"}
-{"message":"2026-12-10T03:00:01Z INFO  payroll new employee tax_file_number=[AU_TFN] start=2027-01-04"}
-{"message":"2026-12-10T03:00:02Z INFO  billing supplier abn=[AU_ABN] paid=10450.75 ref=INV-20931"}
-{"message":"2026-12-10T03:00:03Z INFO  claims card medicare=[AU_MEDICARE] item=23 benefit=42.60"}
-{"message":"2026-12-10T03:00:04Z ERROR storage could not read object: aws_access_key_id=[API_KEY] region=ap-southeast-2 bucket=reports"}
-{"message":"2026-12-10T03:00:05Z INFO  request done method=GET path=/v1/orders/123456789 status=200 ms=12"}
-{"message":"2026-12-10T03:00:06Z WARN  order 987654321 rejected: reference number checksum mismatch"}
-{"message":"2026-12-10T03:00:07Z INFO  support ticket created customer_id=C-8841 subject=\"report export\""}
-{"message":"2026-12-10T03:00:08Z INFO  refund issued to card [CREDIT_CARD] amount=42.60"}

wall time: 91844ms; failures: 3
run artifacts: <workdir>
```

#### Logstash 9.5.7

Exit code 1. Transcript: `integrations/logstash-proof.txt`; run directory: `integrations/logstash-run/` (the sink output, the dead-letter file, the service log).

```text
host: 4 cpus, 6144 MB RAM, load 1.06 2.27 2.39
logstash home: <logstash home> (logstash 9.5.7)
pii-svc binary: pii-svc, built from this repository (sha256 cb48951fc5e40f30...)

== 1. happy path
Logstash exited early; its log (tail):
Using LS_JAVA_HOME defined java: <logstash home>/jdk.
WARNING: Logstash comes bundled with the recommended JDK(Temurin-21.0.13+9), but is overridden by the version defined in LS_JAVA_HOME. Consider clearing LS_JAVA_HOME to use the bundled JDK.
Sending Logstash logs to <logstash home>/logs which is now configured via log4j2.properties
[2026-12-15T03:20:33,286][INFO ][logstash.runner          ] Log4j configuration path used is: <logstash home>/config/log4j2.properties
[2026-12-15T03:20:33,290][INFO ][logstash.runner          ] Starting Logstash {"logstash.version" => "9.5.7", "jruby.version" => "jruby 10.0.8.0 (3.4.12) 2026-11-05 ef393d4e54 OpenJDK 64-Bit Server VM 21.0.13+9-LTS on 21.0.13+9-LTS +indy +jit [x86_64-linux]"}
[2026-12-15T03:20:33,291][INFO ][logstash.runner          ] JVM bootstrap flags: [-Xms1g, -Xmx1g, -Djava.awt.headless=true, -Dfile.encoding=UTF-8, -XX:+HeapDumpOnOutOfMemoryError, -Djava.security.egd=file:/dev/urandom, -Xms256m, -Xmx512m, -Djruby.regexp.interruptible=true, -Djruby.compile.invokedynamic=true, -Djdk.io.File.enableADS=true, -Dlog4j2.isThreadContextMapInheritable=true, --add-exports=jdk.compiler/com.sun.tools.javac.api=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.file=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.parser=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.tree=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.util=ALL-UNNAMED, --add-opens=java.base/java.security=ALL-UNNAMED, --add-opens=java.base/java.io=ALL-UNNAMED, --add-opens=java.base/java.nio.channels=ALL-UNNAMED, --add-opens=java.base/sun.nio.ch=ALL-UNNAMED, --add-opens=java.management/sun.management=ALL-UNNAMED, -Dio.netty.allocator.maxOrder=11, -XX:-UseBASE64Intrinsics]
[2026-12-15T03:20:33,320][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-string-length` configured to `200000000` (logstash default)
[2026-12-15T03:20:33,320][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-number-length` configured to `10000` (logstash default)
[2026-12-15T03:20:33,320][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-nesting-depth` configured to `1000` (logstash default)
[2026-12-15T03:20:33,324][INFO ][org.logstash.settings.WritableDirectorySetting] Creating directory for setting path.queue: <logstash home>/data/queue
[2026-12-15T03:20:33,325][INFO ][org.logstash.settings.WritableDirectorySetting] Creating directory for setting path.dead_letter_queue: <logstash home>/data/dead_letter_queue
[2026-12-15T03:20:33,407][WARN ][logstash.config.source.multilocal] Ignoring the 'pipelines.yml' file because command line options are specified
[2026-12-15T03:20:33,422][INFO ][logstash.agent           ] No persistent UUID file found. Generating new UUID {uuid: "ad05619f-34a3-4123-920d-e3587bcc4a88", path: "<logstash home>/data/uuid"}
[2026-12-15T03:20:33,780][INFO ][logstash.agent           ] Successfully started Logstash API endpoint {port: 9600, ssl_enabled: false}
[2026-12-15T03:20:34,220][WARN ][deprecation.logstash.codecs.jsonlines] The default value for `decode_size_limit_bytes`, currently at 512Mb, will be lowered in a future version to prevent Out of Memory errors from abnormally large messages or missing delimiters. Please set a value that reflects the largest expected message size (e.g. 20971520 for 20Mb)
[2026-12-15T03:20:34,221][INFO ][logstash.codecs.jsonlines] ECS compatibility is enabled but `target` option was not specified. This may cause fields to be set at the top-level of the event where they are likely to clash with the Elastic Common Schema. It is recommended to set the `target` option to avoid potential schema conflicts (if your data is ECS compliant or non-conflicting, feel free to ignore this message)
[2026-12-15T03:20:34,225][ERROR][logstash.outputs.file    ] Unknown setting 'format' for file
[2026-12-15T03:20:34,231][ERROR][logstash.agent           ] Failed to execute action {action: LogStash::PipelineAction::Create/pipeline_id:main, exception: "Java::JavaLang::IllegalStateException", message: "Unable to configure plugins: (ConfigurationError) Something is wrong with your configuration.", backtrace: ["org.logstash.config.ir.CompiledPipeline.<init>(CompiledPipeline.java:167)", "org.logstash.execution.AbstractPipelineExt.initialize(AbstractPipelineExt.java:246)", "org.logstash.execution.AbstractPipelineExt$INVOKER$i$initialize.call(AbstractPipelineExt$INVOKER$i$initialize.gen)", "org.jruby.internal.runtime.methods.JavaMethod$JavaMethodN.call(JavaMethod.java:845)", "org.jruby.ir.runtime.IRRuntimeHelpers.instanceSuper(IRRuntimeHelpers.java:1416)", "org.jruby.ir.instructions.InstanceSuperInstr.interpret(InstanceSuperInstr.java:128)", "org.jruby.ir.interpreter.InterpreterEngine.processCall(InterpreterEngine.java:372)", "org.jruby.ir.interpreter.StartupInterpreterEngine.interpret(StartupInterpreterEngine.java:66)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.INTERPRET_METHOD(MixedModeIRMethod.java:133)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.call(MixedModeIRMethod.java:120)", "org.jruby.runtime.callsite.CachingCallSite.cacheAndCall(CachingCallSite.java:446)", "org.jruby.runtime.callsite.CachingCallSite.call(CachingCallSite.java:92)", "org.jruby.RubyClass.newInstance(RubyClass.java:1050)", "org.jruby.RubyClass$INVOKER$i$newInstance.call(RubyClass$INVOKER$i$newInstance.gen)", "org.jruby.runtime.callsite.CachingCallSite.cacheAndCall(CachingCallSite.java:446)", "org.jruby.runtime.callsite.CachingCallSite.call(CachingCallSite.java:92)", "org.jruby.ir.instructions.CallBase.interpret(CallBase.java:551)", "org.jruby.ir.interpreter.InterpreterEngine.processCall(InterpreterEngine.java:372)", "org.jruby.ir.interpreter.StartupInterpreterEngine.interpret(StartupInterpreterEngine.java:66)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.INTERPRET_METHOD(MixedModeIRMethod.java:133)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.call(MixedModeIRMethod.java:120)", "org.jruby.ir.targets.indy.InvokeSite.performIndirectCall(InvokeSite.java:893)", "org.jruby.ir.targets.indy.InvokeSite.invoke(InvokeSite.java:797)", "opt.logstash_minus_rootfs.rootfs.usr.share.logstash.logstash_minus_core.lib.logstash.agent.️❤ {} converge_state #0(<logstash home>/logstash-core/lib/logstash/agent.rb:450)", "org.jruby.runtime.CompiledIRBlockBody.callDirect(CompiledIRBlockBody.java:141)", "org.jruby.runtime.MixedModeIRBlockBody.callDirect(MixedModeIRBlockBody.java:105)", "org.jruby.runtime.IRBlockBody.call(IRBlockBody.java:66)", "org.jruby.runtime.IRBlockBody.call(IRBlockBody.java:60)", "org.jruby.runtime.Block.call(Block.java:150)", "org.jruby.RubyProc.call(RubyProc.java:396)", "org.jruby.internal.runtime.RubyRunnable.run(RubyRunnable.java:123)", "java.base/java.lang.Thread.run(Thread.java:1583)"], cause: {exception: Java::OrgJrubyExceptions::Exception, message: "(ConfigurationError) Something is wrong with your configuration.", backtrace: ["RUBY.config_init(<logstash home>/logstash-core/lib/logstash/config/mixin.rb:111)", "RUBY.initialize(<logstash home>/logstash-core/lib/logstash/outputs/base.rb:80)", "org.logstash.plugins.factory.ContextualizerExt.initialize(org/logstash/plugins/factory/ContextualizerExt.java:97)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "org.logstash.plugins.factory.ContextualizerExt.initialize_plugin(org/logstash/plugins/factory/ContextualizerExt.java:80)", "org.logstash.plugins.factory.ContextualizerExt.initialize_plugin(org/logstash/plugins/factory/ContextualizerExt.java:53)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "org.logstash.config.ir.compiler.OutputDelegatorExt.initialize(org/logstash/config/ir/compiler/OutputDelegatorExt.java:79)", "org.logstash.config.ir.compiler.OutputDelegatorExt.initialize(org/logstash/config/ir/compiler/OutputDelegatorExt.java:56)", "org.logstash.plugins.factory.PluginFactoryExt.plugin(org/logstash/plugins/factory/PluginFactoryExt.java:241)", "org.logstash.execution.AbstractPipelineExt.initialize(org/logstash/execution/AbstractPipelineExt.java:246)", "RUBY.initialize(<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:47)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "RUBY.execute(<logstash home>/logstash-core/lib/logstash/pipeline_action/create.rb:50)", "opt.logstash_minus_rootfs.rootfs.usr.share.logstash.logstash_minus_core.lib.logstash.agent.converge_state(<logstash home>/logstash-core/lib/logstash/agent.rb:450)"]}}
[2026-12-15T03:20:34,244][INFO ][logstash.runner          ] Logstash shut down.
[2026-12-15T03:20:34,245][FATAL][org.logstash.Logstash    ] Logstash stopped processing because of an error: (SystemExit) exit
org.jruby.exceptions.SystemExit: (SystemExit) exit
	at org.jruby.RubyKernel.exit(org/jruby/RubyKernel.java:976)
	at org.jruby.RubyKernel.exit(org/jruby/RubyKernel.java:934)
	at opt.logstash_minus_rootfs.rootfs.usr.share.logstash.lib.bootstrap.environment.<main>(<logstash home>/lib/bootstrap/environment.rb:90)
FAIL  fewer than 9 events in the output file after 120s

== 2. fail closed: pii-svc stopped while Logstash keeps running
Logstash exited early; its log (tail):
Using LS_JAVA_HOME defined java: <logstash home>/jdk.
WARNING: Logstash comes bundled with the recommended JDK(Temurin-21.0.13+9), but is overridden by the version defined in LS_JAVA_HOME. Consider clearing LS_JAVA_HOME to use the bundled JDK.
Sending Logstash logs to <logstash home>/logs which is now configured via log4j2.properties
[2026-12-15T03:20:33,286][INFO ][logstash.runner          ] Log4j configuration path used is: <logstash home>/config/log4j2.properties
[2026-12-15T03:20:33,290][INFO ][logstash.runner          ] Starting Logstash {"logstash.version" => "9.5.7", "jruby.version" => "jruby 10.0.8.0 (3.4.12) 2026-11-05 ef393d4e54 OpenJDK 64-Bit Server VM 21.0.13+9-LTS on 21.0.13+9-LTS +indy +jit [x86_64-linux]"}
[2026-12-15T03:20:33,291][INFO ][logstash.runner          ] JVM bootstrap flags: [-Xms1g, -Xmx1g, -Djava.awt.headless=true, -Dfile.encoding=UTF-8, -XX:+HeapDumpOnOutOfMemoryError, -Djava.security.egd=file:/dev/urandom, -Xms256m, -Xmx512m, -Djruby.regexp.interruptible=true, -Djruby.compile.invokedynamic=true, -Djdk.io.File.enableADS=true, -Dlog4j2.isThreadContextMapInheritable=true, --add-exports=jdk.compiler/com.sun.tools.javac.api=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.file=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.parser=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.tree=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.util=ALL-UNNAMED, --add-opens=java.base/java.security=ALL-UNNAMED, --add-opens=java.base/java.io=ALL-UNNAMED, --add-opens=java.base/java.nio.channels=ALL-UNNAMED, --add-opens=java.base/sun.nio.ch=ALL-UNNAMED, --add-opens=java.management/sun.management=ALL-UNNAMED, -Dio.netty.allocator.maxOrder=11, -XX:-UseBASE64Intrinsics]
[2026-12-15T03:20:33,320][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-string-length` configured to `200000000` (logstash default)
[2026-12-15T03:20:33,320][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-number-length` configured to `10000` (logstash default)
[2026-12-15T03:20:33,320][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-nesting-depth` configured to `1000` (logstash default)
[2026-12-15T03:20:33,324][INFO ][org.logstash.settings.WritableDirectorySetting] Creating directory for setting path.queue: <logstash home>/data/queue
[2026-12-15T03:20:33,325][INFO ][org.logstash.settings.WritableDirectorySetting] Creating directory for setting path.dead_letter_queue: <logstash home>/data/dead_letter_queue
[2026-12-15T03:20:33,407][WARN ][logstash.config.source.multilocal] Ignoring the 'pipelines.yml' file because command line options are specified
[2026-12-15T03:20:33,422][INFO ][logstash.agent           ] No persistent UUID file found. Generating new UUID {uuid: "ad05619f-34a3-4123-920d-e3587bcc4a88", path: "<logstash home>/data/uuid"}
[2026-12-15T03:20:33,780][INFO ][logstash.agent           ] Successfully started Logstash API endpoint {port: 9600, ssl_enabled: false}
[2026-12-15T03:20:34,220][WARN ][deprecation.logstash.codecs.jsonlines] The default value for `decode_size_limit_bytes`, currently at 512Mb, will be lowered in a future version to prevent Out of Memory errors from abnormally large messages or missing delimiters. Please set a value that reflects the largest expected message size (e.g. 20971520 for 20Mb)
[2026-12-15T03:20:34,221][INFO ][logstash.codecs.jsonlines] ECS compatibility is enabled but `target` option was not specified. This may cause fields to be set at the top-level of the event where they are likely to clash with the Elastic Common Schema. It is recommended to set the `target` option to avoid potential schema conflicts (if your data is ECS compliant or non-conflicting, feel free to ignore this message)
[2026-12-15T03:20:34,225][ERROR][logstash.outputs.file    ] Unknown setting 'format' for file
[2026-12-15T03:20:34,231][ERROR][logstash.agent           ] Failed to execute action {action: LogStash::PipelineAction::Create/pipeline_id:main, exception: "Java::JavaLang::IllegalStateException", message: "Unable to configure plugins: (ConfigurationError) Something is wrong with your configuration.", backtrace: ["org.logstash.config.ir.CompiledPipeline.<init>(CompiledPipeline.java:167)", "org.logstash.execution.AbstractPipelineExt.initialize(AbstractPipelineExt.java:246)", "org.logstash.execution.AbstractPipelineExt$INVOKER$i$initialize.call(AbstractPipelineExt$INVOKER$i$initialize.gen)", "org.jruby.internal.runtime.methods.JavaMethod$JavaMethodN.call(JavaMethod.java:845)", "org.jruby.ir.runtime.IRRuntimeHelpers.instanceSuper(IRRuntimeHelpers.java:1416)", "org.jruby.ir.instructions.InstanceSuperInstr.interpret(InstanceSuperInstr.java:128)", "org.jruby.ir.interpreter.InterpreterEngine.processCall(InterpreterEngine.java:372)", "org.jruby.ir.interpreter.StartupInterpreterEngine.interpret(StartupInterpreterEngine.java:66)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.INTERPRET_METHOD(MixedModeIRMethod.java:133)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.call(MixedModeIRMethod.java:120)", "org.jruby.runtime.callsite.CachingCallSite.cacheAndCall(CachingCallSite.java:446)", "org.jruby.runtime.callsite.CachingCallSite.call(CachingCallSite.java:92)", "org.jruby.RubyClass.newInstance(RubyClass.java:1050)", "org.jruby.RubyClass$INVOKER$i$newInstance.call(RubyClass$INVOKER$i$newInstance.gen)", "org.jruby.runtime.callsite.CachingCallSite.cacheAndCall(CachingCallSite.java:446)", "org.jruby.runtime.callsite.CachingCallSite.call(CachingCallSite.java:92)", "org.jruby.ir.instructions.CallBase.interpret(CallBase.java:551)", "org.jruby.ir.interpreter.InterpreterEngine.processCall(InterpreterEngine.java:372)", "org.jruby.ir.interpreter.StartupInterpreterEngine.interpret(StartupInterpreterEngine.java:66)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.INTERPRET_METHOD(MixedModeIRMethod.java:133)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.call(MixedModeIRMethod.java:120)", "org.jruby.ir.targets.indy.InvokeSite.performIndirectCall(InvokeSite.java:893)", "org.jruby.ir.targets.indy.InvokeSite.invoke(InvokeSite.java:797)", "opt.logstash_minus_rootfs.rootfs.usr.share.logstash.logstash_minus_core.lib.logstash.agent.️❤ {} converge_state #0(<logstash home>/logstash-core/lib/logstash/agent.rb:450)", "org.jruby.runtime.CompiledIRBlockBody.callDirect(CompiledIRBlockBody.java:141)", "org.jruby.runtime.MixedModeIRBlockBody.callDirect(MixedModeIRBlockBody.java:105)", "org.jruby.runtime.IRBlockBody.call(IRBlockBody.java:66)", "org.jruby.runtime.IRBlockBody.call(IRBlockBody.java:60)", "org.jruby.runtime.Block.call(Block.java:150)", "org.jruby.RubyProc.call(RubyProc.java:396)", "org.jruby.internal.runtime.RubyRunnable.run(RubyRunnable.java:123)", "java.base/java.lang.Thread.run(Thread.java:1583)"], cause: {exception: Java::OrgJrubyExceptions::Exception, message: "(ConfigurationError) Something is wrong with your configuration.", backtrace: ["RUBY.config_init(<logstash home>/logstash-core/lib/logstash/config/mixin.rb:111)", "RUBY.initialize(<logstash home>/logstash-core/lib/logstash/outputs/base.rb:80)", "org.logstash.plugins.factory.ContextualizerExt.initialize(org/logstash/plugins/factory/ContextualizerExt.java:97)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "org.logstash.plugins.factory.ContextualizerExt.initialize_plugin(org/logstash/plugins/factory/ContextualizerExt.java:80)", "org.logstash.plugins.factory.ContextualizerExt.initialize_plugin(org/logstash/plugins/factory/ContextualizerExt.java:53)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "org.logstash.config.ir.compiler.OutputDelegatorExt.initialize(org/logstash/config/ir/compiler/OutputDelegatorExt.java:79)", "org.logstash.config.ir.compiler.OutputDelegatorExt.initialize(org/logstash/config/ir/compiler/OutputDelegatorExt.java:56)", "org.logstash.plugins.factory.PluginFactoryExt.plugin(org/logstash/plugins/factory/PluginFactoryExt.java:241)", "org.logstash.execution.AbstractPipelineExt.initialize(org/logstash/execution/AbstractPipelineExt.java:246)", "RUBY.initialize(<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:47)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "RUBY.execute(<logstash home>/logstash-core/lib/logstash/pipeline_action/create.rb:50)", "opt.logstash_minus_rootfs.rootfs.usr.share.logstash.logstash_minus_core.lib.logstash.agent.converge_state(<logstash home>/logstash-core/lib/logstash/agent.rb:450)"]}}
[2026-12-15T03:20:34,244][INFO ][logstash.runner          ] Logstash shut down.
[2026-12-15T03:20:34,245][FATAL][org.logstash.Logstash    ] Logstash stopped processing because of an error: (SystemExit) exit
org.jruby.exceptions.SystemExit: (SystemExit) exit
	at org.jruby.RubyKernel.exit(org/jruby/RubyKernel.java:976)
	at org.jruby.RubyKernel.exit(org/jruby/RubyKernel.java:934)
	at opt.logstash_minus_rootfs.rootfs.usr.share.logstash.lib.bootstrap.environment.<main>(<logstash home>/lib/bootstrap/environment.rb:90)
FAIL  the appended line never reached the dead-letter file

== 3. wrong token: pii-svc refuses, nothing may reach the output
Logstash exited early; its log (tail):
Using LS_JAVA_HOME defined java: <logstash home>/jdk.
WARNING: Logstash comes bundled with the recommended JDK(Temurin-21.0.13+9), but is overridden by the version defined in LS_JAVA_HOME. Consider clearing LS_JAVA_HOME to use the bundled JDK.
Sending Logstash logs to <logstash home>/logs which is now configured via log4j2.properties
[2026-12-15T03:20:40,999][INFO ][logstash.runner          ] Log4j configuration path used is: <logstash home>/config/log4j2.properties
[2026-12-15T03:20:41,002][INFO ][logstash.runner          ] Starting Logstash {"logstash.version" => "9.5.7", "jruby.version" => "jruby 10.0.8.0 (3.4.12) 2026-11-05 ef393d4e54 OpenJDK 64-Bit Server VM 21.0.13+9-LTS on 21.0.13+9-LTS +indy +jit [x86_64-linux]"}
[2026-12-15T03:20:41,002][INFO ][logstash.runner          ] JVM bootstrap flags: [-Xms1g, -Xmx1g, -Djava.awt.headless=true, -Dfile.encoding=UTF-8, -XX:+HeapDumpOnOutOfMemoryError, -Djava.security.egd=file:/dev/urandom, -Xms256m, -Xmx512m, -Djruby.regexp.interruptible=true, -Djruby.compile.invokedynamic=true, -Djdk.io.File.enableADS=true, -Dlog4j2.isThreadContextMapInheritable=true, --add-exports=jdk.compiler/com.sun.tools.javac.api=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.file=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.parser=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.tree=ALL-UNNAMED, --add-exports=jdk.compiler/com.sun.tools.javac.util=ALL-UNNAMED, --add-opens=java.base/java.security=ALL-UNNAMED, --add-opens=java.base/java.io=ALL-UNNAMED, --add-opens=java.base/java.nio.channels=ALL-UNNAMED, --add-opens=java.base/sun.nio.ch=ALL-UNNAMED, --add-opens=java.management/sun.management=ALL-UNNAMED, -Dio.netty.allocator.maxOrder=11, -XX:-UseBASE64Intrinsics]
[2026-12-15T03:20:41,018][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-string-length` configured to `200000000` (logstash default)
[2026-12-15T03:20:41,018][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-number-length` configured to `10000` (logstash default)
[2026-12-15T03:20:41,018][INFO ][org.logstash.jackson.StreamReadConstraintsUtil] Jackson default value override `logstash.jackson.stream-read-constraints.max-nesting-depth` configured to `1000` (logstash default)
[2026-12-15T03:20:41,086][WARN ][logstash.config.source.multilocal] Ignoring the 'pipelines.yml' file because command line options are specified
[2026-12-15T03:20:41,427][INFO ][logstash.agent           ] Successfully started Logstash API endpoint {port: 9600, ssl_enabled: false}
[2026-12-15T03:20:41,726][WARN ][deprecation.logstash.codecs.jsonlines] The default value for `decode_size_limit_bytes`, currently at 512Mb, will be lowered in a future version to prevent Out of Memory errors from abnormally large messages or missing delimiters. Please set a value that reflects the largest expected message size (e.g. 20971520 for 20Mb)
[2026-12-15T03:20:41,727][INFO ][logstash.codecs.jsonlines] ECS compatibility is enabled but `target` option was not specified. This may cause fields to be set at the top-level of the event where they are likely to clash with the Elastic Common Schema. It is recommended to set the `target` option to avoid potential schema conflicts (if your data is ECS compliant or non-conflicting, feel free to ignore this message)
[2026-12-15T03:20:41,728][ERROR][logstash.outputs.file    ] Unknown setting 'format' for file
[2026-12-15T03:20:41,732][ERROR][logstash.agent           ] Failed to execute action {action: LogStash::PipelineAction::Create/pipeline_id:main, exception: "Java::JavaLang::IllegalStateException", message: "Unable to configure plugins: (ConfigurationError) Something is wrong with your configuration.", backtrace: ["org.logstash.config.ir.CompiledPipeline.<init>(CompiledPipeline.java:167)", "org.logstash.execution.AbstractPipelineExt.initialize(AbstractPipelineExt.java:246)", "org.logstash.execution.AbstractPipelineExt$INVOKER$i$initialize.call(AbstractPipelineExt$INVOKER$i$initialize.gen)", "org.jruby.internal.runtime.methods.JavaMethod$JavaMethodN.call(JavaMethod.java:845)", "org.jruby.ir.runtime.IRRuntimeHelpers.instanceSuper(IRRuntimeHelpers.java:1416)", "org.jruby.ir.instructions.InstanceSuperInstr.interpret(InstanceSuperInstr.java:128)", "org.jruby.ir.interpreter.InterpreterEngine.processCall(InterpreterEngine.java:372)", "org.jruby.ir.interpreter.StartupInterpreterEngine.interpret(StartupInterpreterEngine.java:66)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.INTERPRET_METHOD(MixedModeIRMethod.java:133)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.call(MixedModeIRMethod.java:120)", "org.jruby.runtime.callsite.CachingCallSite.cacheAndCall(CachingCallSite.java:446)", "org.jruby.runtime.callsite.CachingCallSite.call(CachingCallSite.java:92)", "org.jruby.RubyClass.newInstance(RubyClass.java:1050)", "org.jruby.RubyClass$INVOKER$i$newInstance.call(RubyClass$INVOKER$i$newInstance.gen)", "org.jruby.runtime.callsite.CachingCallSite.cacheAndCall(CachingCallSite.java:446)", "org.jruby.runtime.callsite.CachingCallSite.call(CachingCallSite.java:92)", "org.jruby.ir.instructions.CallBase.interpret(CallBase.java:551)", "org.jruby.ir.interpreter.InterpreterEngine.processCall(InterpreterEngine.java:372)", "org.jruby.ir.interpreter.StartupInterpreterEngine.interpret(StartupInterpreterEngine.java:66)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.INTERPRET_METHOD(MixedModeIRMethod.java:133)", "org.jruby.internal.runtime.methods.MixedModeIRMethod.call(MixedModeIRMethod.java:120)", "org.jruby.ir.targets.indy.InvokeSite.performIndirectCall(InvokeSite.java:893)", "org.jruby.ir.targets.indy.InvokeSite.invoke(InvokeSite.java:797)", "opt.logstash_minus_rootfs.rootfs.usr.share.logstash.logstash_minus_core.lib.logstash.agent.️❤ {} converge_state #0(<logstash home>/logstash-core/lib/logstash/agent.rb:450)", "org.jruby.runtime.CompiledIRBlockBody.callDirect(CompiledIRBlockBody.java:141)", "org.jruby.runtime.MixedModeIRBlockBody.callDirect(MixedModeIRBlockBody.java:105)", "org.jruby.runtime.IRBlockBody.call(IRBlockBody.java:66)", "org.jruby.runtime.IRBlockBody.call(IRBlockBody.java:60)", "org.jruby.runtime.Block.call(Block.java:150)", "org.jruby.RubyProc.call(RubyProc.java:396)", "org.jruby.internal.runtime.RubyRunnable.run(RubyRunnable.java:123)", "java.base/java.lang.Thread.run(Thread.java:1583)"], cause: {exception: Java::OrgJrubyExceptions::Exception, message: "(ConfigurationError) Something is wrong with your configuration.", backtrace: ["RUBY.config_init(<logstash home>/logstash-core/lib/logstash/config/mixin.rb:111)", "RUBY.initialize(<logstash home>/logstash-core/lib/logstash/outputs/base.rb:80)", "org.logstash.plugins.factory.ContextualizerExt.initialize(org/logstash/plugins/factory/ContextualizerExt.java:97)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "org.logstash.plugins.factory.ContextualizerExt.initialize_plugin(org/logstash/plugins/factory/ContextualizerExt.java:80)", "org.logstash.plugins.factory.ContextualizerExt.initialize_plugin(org/logstash/plugins/factory/ContextualizerExt.java:53)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "org.logstash.config.ir.compiler.OutputDelegatorExt.initialize(org/logstash/config/ir/compiler/OutputDelegatorExt.java:79)", "org.logstash.config.ir.compiler.OutputDelegatorExt.initialize(org/logstash/config/ir/compiler/OutputDelegatorExt.java:56)", "org.logstash.plugins.factory.PluginFactoryExt.plugin(org/logstash/plugins/factory/PluginFactoryExt.java:241)", "org.logstash.execution.AbstractPipelineExt.initialize(org/logstash/execution/AbstractPipelineExt.java:246)", "RUBY.initialize(<logstash home>/logstash-core/lib/logstash/java_pipeline.rb:47)", "org.jruby.RubyClass.new(org/jruby/RubyClass.java:1050)", "RUBY.execute(<logstash home>/logstash-core/lib/logstash/pipeline_action/create.rb:50)", "opt.logstash_minus_rootfs.rootfs.usr.share.logstash.logstash_minus_core.lib.logstash.agent.converge_state(<logstash home>/logstash-core/lib/logstash/agent.rb:450)"]}}
[2026-12-15T03:20:41,740][INFO ][logstash.runner          ] Logstash shut down.
[2026-12-15T03:20:41,741][FATAL][org.logstash.Logstash    ] Logstash stopped processing because of an error: (SystemExit) exit
org.jruby.exceptions.SystemExit: (SystemExit) exit
	at org.jruby.RubyKernel.exit(org/jruby/RubyKernel.java:976)
	at org.jruby.RubyKernel.exit(org/jruby/RubyKernel.java:934)
	at opt.logstash_minus_rootfs.rootfs.usr.share.logstash.lib.bootstrap.environment.<main>(<logstash home>/lib/bootstrap/environment.rb:90)
FAIL  fewer than 9 events in the dead-letter file after 120s

== diff against expected.out
DIFFERENT: see <workdir>
--- expected.out	2026-12-15 03:04:19.611469814 +0000
+++ <workdir>	2026-12-15 03:20:42.278520087 +0000
@@ -1,9 +0,0 @@
-{"message":"2026-12-10T03:00:00Z INFO  auth login ok user=[EMAIL_ADDRESS] via=web"}
-{"message":"2026-12-10T03:00:01Z INFO  payroll new employee tax_file_number=[AU_TFN] start=2027-01-04"}
-{"message":"2026-12-10T03:00:02Z INFO  billing supplier abn=[AU_ABN] paid=10450.75 ref=INV-20931"}
-{"message":"2026-12-10T03:00:03Z INFO  claims card medicare=[AU_MEDICARE] item=23 benefit=42.60"}
-{"message":"2026-12-10T03:00:04Z ERROR storage could not read object: aws_access_key_id=[API_KEY] region=ap-southeast-2 bucket=reports"}
-{"message":"2026-12-10T03:00:05Z INFO  request done method=GET path=/v1/orders/123456789 status=200 ms=12"}
-{"message":"2026-12-10T03:00:06Z WARN  order 987654321 rejected: reference number checksum mismatch"}
-{"message":"2026-12-10T03:00:07Z INFO  support ticket created customer_id=C-8841 subject=\"report export\""}
-{"message":"2026-12-10T03:00:08Z INFO  refund issued to card [CREDIT_CARD] amount=42.60"}

wall time: 14659ms; failures: 4
run artifacts: <workdir>
```

#### Vector 0.63.0 (native processes)

Exit code ?. Transcript: `integrations/vector-native-proof.txt`; run directory: `integrations/vector-native-run/` (the sink output, the dead-letter file, the service log).

```text
vector.toml paths: /vector/in and /vector/data are real directories for this proof
host: 4 cpus, 6144 MB RAM, 6001 MB available, load 1.77 2.37 2.42
pii-svc binary: <workdir> sha256:cb48951fc5e40f30a5d9c2ce8cdef122843e05d3945f6cb813701f20a2384aae
vector  binary: <workdir> sha256:075368b3b7bce5c14b4094fb5f2a67febaa7b86ffb173191aa67501ee8e72884
vector  --version: vector 0.63.0 (x86_64-unknown-linux-musl 62db166 2026-11-30 17:46:15.711340771)

== 1. happy path
timing: pii-svc healthy 4ms after it started; 9 events in the sink 207ms after Vector started

== 2. fail closed: pii-svc stopped while Vector keeps running
PASS  sink output unchanged: 9 lines, expected 9
PASS  appended line absent from the sink output
PASS  appended line is in the dead-letter file (1 line there)
PASS  dead-letter copy carries the drop reason
PASS  Vector still running
dead-letter line as written:
{"file":"/vector/in/app.log","host":"sweep-542-r6-build","message":"2026-12-10T03:00:09Z INFO  FAIL_CLOSED_SENTINEL payroll tax_file_number=123 456 782 sent while pii-svc is down","metadata":{"dropped":{"component_id":"redact","component_kind":"transform","component_type":"remap","message":"pii-svc call failed: function call error for \"http_request\" at (977:1116): HTTP request failed: Request failed after 3 retries (url: http://127.0.0.1:7780/redact, method: POST, headers: { \"Authorization\": \"***\", \"Content-Type\": \"application/json\" })","reason":"abort"}},"source_type":"file","timestamp":"2026-12-15T03:20:46.673842853Z"}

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
{"authorization":"Bearer <token>","file":"/vector/in/app.log","host":"sweep-542-r6-build","message":"2026-12-10T03:00:00Z INFO  auth login ok user=[EMAIL_ADDRESS] via=web","path":"/v1/logs","source_type":"file","timestamp":"2026-12-15T03:20:56.920913530Z"}

== diff against expected.out
identical: 9 lines match expected.out

wall time: 17838ms; failures: 0
run artifacts: <workdir>
```

### The resonance web with a public-domain novel as its prose corpus (ablation)

`PII_RESONANCE_PROSE` pointed at Project Gutenberg 1342 (772,386 bytes, sha256 `3f6bb9d6f78e0293...`), the same corpus, the same arm:

| Measure | Value |
|---|---:|
| Predictions / gold spans | 14,497 / 10,398 |
| Recall (a gold span covered at least half) | 0.409 |
| Precision (a prediction overlapping any gold span) | 0.100 |
| Hard-negative false positives | 2,166 |
| Redacted characters / gold characters | 414,078 / 164,813 |
| Throughput, 2,000 documents, wall | 885,588 documents a second (301.8 MB/s) |
| Throughput, one pinned core, the concatenated text | 285.0 MB/s |

Files: `resonance-novel.md`, `resonance-novel.json`, `findings/terredactal_resonance_novel.findings.jsonl`, `raw/terredactal_resonance_novel.*`, `raw/pinned_one_resonance_novel.stats`.
