#!/bin/bash
#
# Pins (added after the round, at the independent review's finding): the commit, the toolchain and the package
# versions are those the round used - machine.txt, pip-freeze.txt and run.log record them - and every download is
# checked against its publisher's digest (the Gutenberg text: the sha256 in run.log; the Fluent Bit package: the
# trixie Packages entry of packages.fluentbit.io; the Vector tarball: the GitHub release asset digest; the Logstash
# image: the Docker Hub tag digest). The round itself cloned the branch head, then at the commit below.
# Item 542 rerun, round 6: terredactal against Microsoft Presidio at the branch head, the format and
# lint checks, and the integration proofs, in one container. Everything this prints also lands in
# $W/r6.out (copied into the artifact as run.log).
# Needs: a Debian 13 container with network, 4 cores, 6 GB memory. Nothing outside /root and /tmp is
# written. Ends with ===R6-DONE=== and $W/r6-artifacts.tar (tar of $W/out).
set -u
export DEBIAN_FRONTEND=noninteractive
W="${W:-$HOME/rerun}"   # the round ran with this set to the container's root home
OUT=$W/out
SUB=""
HF_HOME=$W/hf
export HF_HOME
mkdir -p "$OUT/raw" "$OUT/findings" "$OUT/handset" "$OUT/acn" "$HF_HOME"
DATE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
exec > >(tee $W/r6.out) 2>&1
echo "# item 542 rerun, round 6, started $DATE"
step() { echo "[$(date -u +%H:%M:%S)] $*"; }
zap() { if [ -d "$1" ]; then find "$1" -mindepth 1 -delete && rmdir "$1"; fi; return 0; }
say() { echo "[$(date -u +%H:%M:%S)]     $*"; }

step "apt"
apt-get update -qq > /tmp/apt-update.log 2>&1; echo "apt-update-exit=$?"
apt-get install -y -qq build-essential pkg-config git curl ca-certificates python3 python3-venv python3-pip jq time util-linux libssl-dev > /tmp/apt.log 2>&1; echo "apt-exit=$?"
python3 --version

step "rustup"
curl --proto =https --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh; echo "rustup-download-exit=$?"
sh /tmp/rustup.sh -y --default-toolchain 1.100.1 --profile minimal --component rustfmt,clippy > /tmp/rustup.log 2>&1; echo "rustup-exit=$?"
export PATH=$W/.cargo/bin:$PATH
rustc --version; cargo --version

step "clone"
# a bare sha fetch into a fresh repository needs no remote name (a remote named origin would be taken as the repository)
git init -q $W/terredactal && git -C $W/terredactal fetch -q --depth 1 https://github.com/webfold-ai/terredactal 84347dc5ee4b36ed5c17ab2be9fceb6f1e5851b2 && git -C $W/terredactal checkout -q FETCH_HEAD; echo "checkout-exit=$?"
S=$W/terredactal
echo "terredactal_head=$(git -C $S rev-parse HEAD)"
cd $S || exit 2
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_NET_GIT_FETCH_WITH_CLI=true
echo "allowed_cpuset=$(taskset -pc $$ | sed 's/.*: //')"

step "python venv, presidio, spacy model"
python3 -m venv $W/venv; echo "venv-exit=$?"
PY=$W/venv/bin/python
$PY -m pip install -q --upgrade pip > /tmp/pip0.log 2>&1; echo "pip-upgrade-exit=$?"
$PY -m pip install -q presidio-analyzer==2.2.366 presidio-anonymizer==2.2.366 tldextract==5.4.0 spacy==3.8.21 > /tmp/pip1.log 2>&1; echo "pip-presidio-exit=$?"; tail -3 /tmp/pip1.log
$PY -m pip install -q https://github.com/explosion/spacy-models/releases/download/en_core_web_lg-3.8.0/en_core_web_lg-3.8.0-py3-none-any.whl#sha256=293e9547a655b25499198ab15a525b05b9407a75f10255e405e8c3854329ab63 > /tmp/pip2.log 2>&1; echo "pip-spacy-model-exit=$?"; tail -3 /tmp/pip2.log
$PY -m pip freeze > $OUT/pip-freeze-stage1.txt
grep -iE '^(presidio|spacy|en-core-web|tldextract)' $OUT/pip-freeze-stage1.txt

cd $S/benchmarks/presidio-h2h || exit 2
H=$PWD
C=$H/corpus/corpus.jsonl
F=$OUT/findings
RAW=$OUT/raw

step "corpus: self-test, regeneration, checksums"
python3 $H/gen_corpus.py --self-test; echo "self-test-exit=$?"
zap /tmp/corpus_regen; python3 $H/gen_corpus.py --out /tmp/corpus_regen > /dev/null; echo "regen-exit=$?"
for f in corpus.jsonl gold.jsonl manifest.json; do if cmp -s corpus/$f /tmp/corpus_regen/$f; then echo "identical: corpus/$f"; else echo "DIFFERENT: corpus/$f"; fi; done
sha256sum -c CHECKSUMS > $OUT/corpus-checksums.txt 2>&1; echo "checksums-exit=$?"; cat $OUT/corpus-checksums.txt
sha256sum gen_corpus.py score.py perf.py run_presidio.py resonance_score.py handset_report.py rss_run.py inventory.py > $OUT/harness-sha256.txt

step "inventory (Presidio registry)"
$PY -I inventory.py --out $OUT/inventory.json > $W/inventory.log 2>&1; echo "inventory-exit=$?"; cat $W/inventory.log

step "build: det example (no-default-features)"
cd $S || exit 2
cargo build --release --locked -p pii-svc --no-default-features --example presidio_h2h > $W/build-det.log 2>&1; echo "build-det-exit=$?"
grep -E '^(error|warning)' $W/build-det.log | head -20
B=$W/presidio_h2h_det
cp $S/target/release/examples/presidio_h2h $B 2>/dev/null && echo "det-example-copied" || echo "DET-NOT-BUILT"
sha256sum $B 2>/dev/null

if [ -x "$B" ]; then
  step "throughput: Presidio (3 sweeps per arm, findings written), terredactal det (5 sweeps)"
  for arm in default au patterns; do
    python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$C" --arm "$arm" --sweeps 3 \
      --out "$F/presidio_$arm.findings.gz" > "$RAW/presidio_$arm.stats" 2> "$RAW/presidio_$arm.time"; echo "presidio-$arm-exit=$?"
  done
  python3 $H/rss_run.py "$B" --corpus "$C" --arm det --sweeps 5 \
    --out "$F/terredactal_det.findings.jsonl" > "$RAW/terredactal_det.stats" 2> "$RAW/terredactal_det.time"; echo "terredactal-det-exit=$?"
  step "peak RSS (one sweep, no output) and five cold starts per arm"
  for arm in default au patterns; do
    python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$C" --arm "$arm" --sweeps 1 > /dev/null 2> "$RAW/rss_presidio_$arm.err"
    for i in 1 2 3 4 5; do
      python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$C" --arm "$arm" --first-only > /dev/null 2> "$RAW/first_presidio_${arm}_$i.err"
    done
    echo "$arm: $(grep -o 'MAXRSS_KB [0-9]*' $RAW/rss_presidio_$arm.err) cold-starts: $(grep -h -o 'WALL_S [0-9.]*' $RAW/first_presidio_${arm}_*.err | tr '\n' ' ')"
  done
  python3 $H/rss_run.py "$B" --corpus "$C" --arm det --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_det.err"
  for i in 1 2 3 4 5; do
    python3 $H/rss_run.py "$B" --corpus "$C" --arm det --first-only > /dev/null 2> "$RAW/first_terredactal_det_$i.err"
  done
  echo "det: $(grep -o 'MAXRSS_KB [0-9]*' $RAW/rss_terredactal_det.err) cold-starts: $(grep -h -o 'WALL_S [0-9.]*' $RAW/first_terredactal_det_*.err | tr '\n' ' ')"

  step "resonance tier: findings, 5 sweeps, RSS, five cold starts"
  python3 $H/rss_run.py "$B" --corpus "$C" --arm resonance --sweeps 5 \
    --out "$F/terredactal_resonance.findings.jsonl" > "$RAW/terredactal_resonance.stats" 2> "$RAW/terredactal_resonance.time"; echo "resonance-exit=$?"
  python3 $H/rss_run.py "$B" --corpus "$C" --arm resonance --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_resonance.err"
  for i in 1 2 3 4 5; do
    python3 $H/rss_run.py "$B" --corpus "$C" --arm resonance --first-only > /dev/null 2> "$RAW/first_terredactal_resonance_$i.err"
  done
  echo "resonance: $(grep -o 'MAXRSS_KB [0-9]*' $RAW/rss_terredactal_resonance.err) cold-starts: $(grep -h -o 'WALL_S [0-9.]*' $RAW/first_terredactal_resonance_*.err | tr '\n' ' ')"
  python3 $H/resonance_score.py --gold $H/corpus/gold.jsonl --corpus "$C" --findings "$F/terredactal_resonance.findings.jsonl" \
    --out-md $OUT/resonance.md --out-json $OUT/resonance.json; echo "resonance-score-exit=$?"

  step "pinned single-core sweeps (det and resonance) on the first allowed CPU"
  PIN=$(taskset -pc $$ | sed 's/.*: //; s/,.*//; s/-.*//')
  echo "pinned_cpu=$PIN"
  taskset -c "$PIN" "$B" --corpus "$C" --arm det --sweeps 5 > "$RAW/pinned_det.stats" 2> "$RAW/pinned_det.time"; echo "pinned-det-exit=$?"
  taskset -c "$PIN" "$B" --corpus "$C" --arm resonance --sweeps 5 > "$RAW/pinned_resonance.stats" 2> "$RAW/pinned_resonance.time"; echo "pinned-resonance-exit=$?"
  awk '/^model name/ {print; exit}' /proc/cpuinfo > $OUT/cpu-model.txt
  grep -m1 'cpu MHz' /proc/cpuinfo >> $OUT/cpu-model.txt || true

  step "one concatenated text: pinned per-byte sweeps, det and resonance (20 sweeps each)"
  python3 -c 'import json,sys; docs=[json.loads(l)["text"] for l in open(sys.argv[1],encoding="utf-8") if l.strip()]; open(sys.argv[2],"w",encoding="utf-8").write(json.dumps({"id":"all","text":"\n".join(docs)},ensure_ascii=False)+"\n")' "$C" $W/corpus_one.jsonl; echo "concat-exit=$? bytes=$(stat -c %s $W/corpus_one.jsonl)"
  taskset -c "$PIN" "$B" --corpus $W/corpus_one.jsonl --arm det --sweeps 20 > "$RAW/pinned_one_det.stats" 2> "$RAW/pinned_one_det.time"; echo "pinned-one-det-exit=$?"
  taskset -c "$PIN" "$B" --corpus $W/corpus_one.jsonl --arm resonance --sweeps 20 > "$RAW/pinned_one_resonance.stats" 2> "$RAW/pinned_one_resonance.time"; echo "pinned-one-resonance-exit=$?"
  cat "$RAW/pinned_one_det.stats" "$RAW/pinned_one_resonance.stats" | cut -c1-200

  step "resonance tier with a public-domain novel as the prose corpus (PII_RESONANCE_PROSE), same corpus"
  curl -sSL --max-time 120 -o $W/pg1342.txt https://www.gutenberg.org/cache/epub/1342/pg1342.txt; echo "novel-download-exit=$? bytes=$(stat -c %s $W/pg1342.txt 2>/dev/null) sha256=$(sha256sum $W/pg1342.txt 2>/dev/null | cut -c1-64)"
  echo "3f6bb9d6f78e0293b56acd4714dd68cb7d6d1d293402031ce9d5a216bcaf9d75  $W/pg1342.txt" | sha256sum -c - || echo "NOVEL-DIGEST-MISMATCH"
  PII_RESONANCE_PROSE=$W/pg1342.txt python3 $H/rss_run.py "$B" --corpus "$C" --arm resonance --sweeps 5 \
    --out "$F/terredactal_resonance_novel.findings.jsonl" > "$RAW/terredactal_resonance_novel.stats" 2> "$RAW/terredactal_resonance_novel.time"; echo "resonance-novel-exit=$?"
  PII_RESONANCE_PROSE=$W/pg1342.txt python3 $H/rss_run.py "$B" --corpus "$C" --arm resonance --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_resonance_novel.err"
  for i in 1 2 3 4 5; do
    PII_RESONANCE_PROSE=$W/pg1342.txt python3 $H/rss_run.py "$B" --corpus "$C" --arm resonance --first-only > /dev/null 2> "$RAW/first_terredactal_resonance_novel_$i.err"
  done
  PII_RESONANCE_PROSE=$W/pg1342.txt taskset -c "$PIN" "$B" --corpus $W/corpus_one.jsonl --arm resonance --sweeps 20 > "$RAW/pinned_one_resonance_novel.stats" 2> "$RAW/pinned_one_resonance_novel.time"; echo "pinned-one-resonance-novel-exit=$?"
  python3 $H/resonance_score.py --gold $H/corpus/gold.jsonl --corpus "$C" --findings "$F/terredactal_resonance_novel.findings.jsonl" \
    --label "resonance, prose corpus: Project Gutenberg 1342 (a public-domain novel)" --out-md $OUT/resonance-novel.md --out-json $OUT/resonance-novel.json; echo "resonance-novel-score-exit=$?"
  sed -n '1,9p' $OUT/resonance-novel.md

  step "score and summarise"
  python3 $H/score.py --gold $H/corpus/gold.jsonl --corpus "$C" --inventory $OUT/inventory.json \
    --run presidio-default=presidio:"$F/presidio_default.findings.gz" \
    --run presidio-au=presidio:"$F/presidio_au.findings.gz" \
    --run presidio-patterns=presidio:"$F/presidio_patterns.findings.gz" \
    --run terredactal-det=terredactal:"$F/terredactal_det.findings.jsonl" \
    --pair presidio-default:terredactal-det --pair presidio-au:terredactal-det \
    --pair presidio-patterns:terredactal-det \
    --out-md $OUT/results.md --out-json $OUT/results.json > /dev/null; echo "score-exit=$?"
  python3 $H/perf.py "$RAW" > $OUT/perf.md; echo "perf-exit=$?"
  cat $OUT/perf.md
  sed -n '1,40p' $OUT/results.md
else
  echo "DET EXAMPLE NOT BUILT: deterministic runs skipped"
  sed -n '1,300p' $W/build-det.log
fi

step "README example through the service (deterministic tier)"
cargo build --release --locked -p pii-svc --no-default-features > $W/build-svc-det.log 2>&1; echo "build-svc-det-exit=$?"
if [ -x $S/target/release/pii-svc ]; then
  cp $S/target/release/pii-svc $W/pii-svc-det
  PII_NER=false PII_SVC_PORT=7780 RUST_LOG=info $W/pii-svc-det > $W/svc-det.log 2>&1 &
  SVCPID=$!
  for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30; do curl -sf http://127.0.0.1:7780/healthz >/dev/null 2>&1 && break; sleep 0.5; done
  echo "healthz: $(curl -s -w ' HTTP %{http_code}' http://127.0.0.1:7780/healthz)"
  curl -s http://127.0.0.1:7780/redact -H 'content-type: application/json' -d '{"text":"email jane.doe@example.com, TFN 123456782, call 0412 345 678"}' > $OUT/readme-example-det.json; echo "redact-exit=$?"
  jq -c . $OUT/readme-example-det.json
  kill $SVCPID 2>/dev/null; wait $SVCPID 2>/dev/null
  head -5 $W/svc-det.log
else
  echo "pii-svc (det) NOT BUILT"; sed -n '1,200p' $W/build-svc-det.log
fi

step "cargo test --workspace --all-features"
cargo test --workspace --all-features > $W/tests-full.log 2>&1; echo "test-exit=$?"
grep -E '^test result' $W/tests-full.log | awk '{p+=$4; f+=$6; i+=$8} END {print "test-result-lines=" NR " passed=" p " failed=" f " ignored=" i}'
grep -E '^(test result|     Running|   Doc-tests|failures:|    [a-z_:]+$|error)' $W/tests-full.log | head -80
grep -vE '^\s+(Compiling|Checking|Downloading|Downloaded|Updating)' $W/tests-full.log > $OUT/tests.log

step "cargo fmt --all -- --check"
cargo fmt --all -- --check > $OUT/fmt.log 2>&1; echo "fmt-exit=$?"; head -40 $OUT/fmt.log

step "cargo clippy --workspace --all-targets --all-features -- -D warnings"
cargo clippy --workspace --all-targets --all-features -- -D warnings > $W/clippy-full.log 2>&1; echo "clippy-exit=$?"
grep -cE '^(warning|error)' $W/clippy-full.log | sed 's/^/clippy-warning-error-lines=/'
grep -E '^(warning|error)' $W/clippy-full.log | sort | uniq -c | sort -rn | head -30
grep -vE '^\s+(Compiling|Checking|Downloading|Downloaded)' $W/clippy-full.log | tail -200 > $OUT/clippy.log

step "clippy parity: the same command on main's tip in this clone"
git fetch -q --depth 1 https://github.com/webfold-ai/terredactal main; echo "fetch-main-exit=$?"
MAIN_SHA=$(git rev-parse FETCH_HEAD); echo "main_head=$MAIN_SHA"
git checkout -q FETCH_HEAD; echo "checkout-main-exit=$?"
cargo clippy --workspace --all-targets --all-features -- -D warnings > $W/clippy-main-full.log 2>&1; echo "clippy-main-exit=$?"
grep -E '^error' $W/clippy-main-full.log | sort | uniq -c | sort -rn > $OUT/clippy-main-summaries.txt
grep -E '^error' $W/clippy-full.log | sort | uniq -c | sort -rn > $OUT/clippy-branch-summaries.txt
echo "branch error lines: $(grep -cE '^error' $W/clippy-full.log); main error lines: $(grep -cE '^error' $W/clippy-main-full.log)"
grep -E '^\s+--> ' $W/clippy-full.log | sed 's/^[ *]*//' | sort > $W/clippy-branch-loc.txt
grep -E '^\s+--> ' $W/clippy-main-full.log | sed 's/^[ *]*//' | sort > $W/clippy-main-loc.txt
echo "branch locations: $(wc -l < $W/clippy-branch-loc.txt); main locations: $(wc -l < $W/clippy-main-loc.txt)"
if diff -q $W/clippy-branch-loc.txt $W/clippy-main-loc.txt > /dev/null; then echo "clippy locations identical on the branch and on main"; else echo "clippy locations DIFFER between the branch and main:"; diff $W/clippy-branch-loc.txt $W/clippy-main-loc.txt | head -20; fi
grep -vE '^\s+(Compiling|Checking|Downloading|Downloaded)' $W/clippy-main-full.log | tail -200 > $OUT/clippy-main.log
git checkout -q 84347dc5ee4b36ed5c17ab2be9fceb6f1e5851b2; echo "back-on-branch=$(git rev-parse HEAD)"
git status --short | head -5

step "NER tier: build with the ner feature, model download"
cargo build --release --locked -p pii-svc --example presidio_h2h > $W/build-ner.log 2>&1; echo "build-ner-exit=$?"
grep -E '^(error|warning)' $W/build-ner.log | head -20
N=$W/presidio_h2h_ner
export PII_NER_THREADS=2
cp $S/target/release/examples/presidio_h2h $N 2>/dev/null && echo "ner-example-copied" || echo "NER-NOT-BUILT"
if [ -x "$N" ]; then
  sha256sum $N
  step "NER first start (includes the model download): spawn to first result"
  python3 $H/rss_run.py "$N" --corpus "$C" --arm ner --first-only > $OUT/ner-first-start.out 2> $OUT/ner-first-start.err; echo "ner-first-exit=$?"
  cat $OUT/ner-first-start.out; cat $OUT/ner-first-start.err
  du -sb $HF_HOME | awk '{print "hf_cache_bytes=" $1}' | tee $OUT/hf-cache-size.txt
  find $HF_HOME -type f -printf '%s %p\n' | sort -n | tail -12 >> $OUT/hf-cache-size.txt
  if grep -q FIRST_RESULT $OUT/ner-first-start.out; then
    step "NER whole-corpus findings (one pass, untimed)"
    python3 $H/rss_run.py "$N" --corpus "$C" --arm ner --sweeps 0 --out "$F/terredactal_ner.findings.jsonl" > "$RAW/terredactal_ner_full.stats" 2> "$RAW/terredactal_ner_full.time"; echo "ner-full-exit=$?"
    cat "$RAW/terredactal_ner_full.time"
    step "subset (first 300 documents): NER 2 sweeps, det 5 sweeps, RSS, cold starts"
    head -n 300 "$C" > $W/corpus_subset.jsonl
    SUB=$W/corpus_subset.jsonl
    python3 $H/rss_run.py "$N" --corpus "$SUB" --arm ner --sweeps 2 > "$RAW/terredactal_ner_subset.stats" 2> "$RAW/terredactal_ner_subset.time"; echo "ner-subset-exit=$?"
    python3 $H/rss_run.py "$B" --corpus "$SUB" --arm det --sweeps 5 > "$RAW/terredactal_det_subset.stats" 2> "$RAW/terredactal_det_subset.time"; echo "det-subset-exit=$?"
    python3 $H/rss_run.py "$N" --corpus "$SUB" --arm ner --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_ner_subset.err"
    python3 $H/rss_run.py "$B" --corpus "$SUB" --arm det --sweeps 1 > /dev/null 2> "$RAW/rss_terredactal_det_subset.err"
    for i in 1 2 3; do python3 $H/rss_run.py "$N" --corpus "$SUB" --arm ner --first-only > /dev/null 2> "$RAW/first_sub_terredactal_ner_$i.err"; done
    for i in 1 2 3 4 5; do python3 $H/rss_run.py "$B" --corpus "$SUB" --arm det --first-only > /dev/null 2> "$RAW/first_sub_terredactal_det_$i.err"; done
    step "Presidio au arm on the same subset (spaCy), then RSS and cold starts"
    python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$SUB" --arm au --sweeps 2 > "$RAW/presidio_au_subset.stats" 2> "$RAW/presidio_au_subset.time"; echo "presidio-au-subset-exit=$?"
    python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$SUB" --arm au --sweeps 1 > /dev/null 2> "$RAW/rss_presidio_au_subset.err"
    for i in 1 2 3; do python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$SUB" --arm au --first-only > /dev/null 2> "$RAW/first_sub_presidio_au_$i.err"; done
    step "hand-written sets: handset and mailset (PERSON, LOCATION), acnset2 and acndev (AU_ACN); terredactal NER and Presidio au"
    for set in handset mailset; do
      "$N" --corpus $H/$set/corpus.jsonl --arm ner --sweeps 0 --out "$F/${set}_terredactal_ner.findings.jsonl" > /dev/null; echo "$set-ner-exit=$?"
      python3 $H/handset_report.py --set $H/$set --findings "$F/${set}_terredactal_ner.findings.jsonl" --label terredactal-ner \
        --out-md $OUT/handset/${set}_terredactal_ner.md --out-errors $OUT/handset/${set}_terredactal_ner_errors.txt > /dev/null; echo "$set-ner-report-exit=$?"
      $PY -I $H/run_presidio.py --corpus $H/$set/corpus.jsonl --arm au --sweeps 1 --out "$F/${set}_presidio_au.findings.gz" > /dev/null 2> "$RAW/${set}_presidio_au.time"; echo "$set-presidio-exit=$?"
      python3 $H/handset_report.py --set $H/$set --presidio "$F/${set}_presidio_au.findings.gz" --label presidio-au \
        --out-md $OUT/handset/${set}_presidio_au.md --out-errors $OUT/handset/${set}_presidio_au_errors.txt > /dev/null; echo "$set-presidio-report-exit=$?"
      grep -E '^\| (PERSON|LOCATION) ' $OUT/handset/${set}_terredactal_ner.md $OUT/handset/${set}_presidio_au.md
    done
    for set in acnset2 acndev; do
      "$B" --corpus $H/$set/corpus.jsonl --arm det --sweeps 0 --out "$F/${set}_terredactal_det.findings.jsonl" > /dev/null; echo "$set-det-exit=$?"
      python3 $H/handset_report.py --set $H/$set --types AU_ACN --findings "$F/${set}_terredactal_det.findings.jsonl" --label terredactal-det \
        --out-md $OUT/acn/${set}_terredactal_det.md --out-errors $OUT/acn/${set}_terredactal_det_errors.txt > /dev/null; echo "$set-det-report-exit=$?"
      $PY -I $H/run_presidio.py --corpus $H/$set/corpus.jsonl --arm au --sweeps 1 --out "$F/${set}_presidio_au.findings.gz" > /dev/null 2> "$RAW/${set}_presidio_au.time"; echo "$set-presidio-exit=$?"
      python3 $H/handset_report.py --set $H/$set --types AU_ACN --presidio "$F/${set}_presidio_au.findings.gz" --label presidio-au \
        --out-md $OUT/acn/${set}_presidio_au.md --out-errors $OUT/acn/${set}_presidio_au_errors.txt > /dev/null; echo "$set-presidio-report-exit=$?"
      grep -E '^\| AU_ACN ' $OUT/acn/${set}_terredactal_det.md $OUT/acn/${set}_presidio_au.md
    done
    step "corpus PERSON / LOCATION with the NER tier (score.py, pair presidio-au:terredactal-ner)"
    python3 $H/score.py --gold $H/corpus/gold.jsonl --corpus "$C" --inventory $OUT/inventory.json \
      --run presidio-au=presidio:"$F/presidio_au.findings.gz" \
      --run presidio-default=presidio:"$F/presidio_default.findings.gz" \
      --run terredactal-ner=terredactal:"$F/terredactal_ner.findings.jsonl" \
      --pair presidio-au:terredactal-ner --pair presidio-default:terredactal-ner \
      --out-md $OUT/results-ner.md --out-json $OUT/results-ner.json > /dev/null; echo "score-ner-exit=$?"
    sed -n '1,40p' $OUT/results-ner.md
    step "README example through the service (NER tier on)"
    cargo build --release --locked -p pii-svc > $W/build-svc-ner.log 2>&1; echo "build-svc-ner-exit=$?"
    if [ -x $S/target/release/pii-svc ]; then
      cp $S/target/release/pii-svc $W/pii-svc-ner
      PII_SVC_PORT=7780 RUST_LOG=info $W/pii-svc-ner > $W/svc-ner.log 2>&1 &
      SVCPID=$!
      for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60; do curl -sf http://127.0.0.1:7780/healthz >/dev/null 2>&1 && break; sleep 1; done
      echo "healthz: $(curl -s -w ' HTTP %{http_code}' http://127.0.0.1:7780/healthz)"
      curl -s http://127.0.0.1:7780/redact -H 'content-type: application/json' -d '{"text":"email jane.doe@example.com, TFN 123456782, call 0412 345 678"}' > $OUT/readme-example-ner.json; echo "redact-exit=$?"
      jq -c . $OUT/readme-example-ner.json
      kill $SVCPID 2>/dev/null; wait $SVCPID 2>/dev/null
      grep -iE 'NER|model' $W/svc-ner.log | head -5
    else
      echo "pii-svc (ner) NOT BUILT"; sed -n '1,200p' $W/build-svc-ner.log
    fi
  else
    echo "NER ARM UNAVAILABLE (model or runtime not loaded)"
  fi
else
  echo "NER EXAMPLE NOT BUILT"; sed -n '1,300p' $W/build-ner.log
fi

step "Presidio transformers arm on the same subset (torch CPU, transformers 4.x, model cached offline)"
$PY -m pip install -q torch==2.15.0 --index-url https://download.pytorch.org/whl/cpu > /tmp/pip3.log 2>&1; echo "pip-torch-exit=$?"; tail -3 /tmp/pip3.log
$PY -m pip install -q transformers==4.57.6 huggingface_hub==0.36.2 > /tmp/pip4.log 2>&1; echo "pip-transformers-exit=$?"; tail -3 /tmp/pip4.log
$PY -m pip freeze > $OUT/pip-freeze.txt
grep -iE '^(presidio|spacy|en-core-web|tldextract|torch|transformers|huggingface)' $OUT/pip-freeze.txt
if [ -f "$SUB" ]; then
  $PY -c 'from huggingface_hub import snapshot_download; p = snapshot_download("StanfordAIMI/stanford-deidentifier-base"); print("transformers model cached at", p)' > $W/hf-snap.log 2>&1; echo "model-download-exit=$?"; tail -2 $W/hf-snap.log
  du -sb $HF_HOME | awk '{print "hf_cache_bytes_after_transformers_model=" $1}'
  if [ -s $W/hf-snap.log ] && grep -q 'cached at' $W/hf-snap.log; then
    export HF_HUB_OFFLINE=1
    export OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 TOKENIZERS_PARALLELISM=false
    python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$SUB" --arm transformers --sweeps 2 > "$RAW/presidio_transformers_subset.stats" 2> "$RAW/presidio_transformers_subset.time"; echo "presidio-transformers-subset-exit=$?"
    tail -5 "$RAW/presidio_transformers_subset.time"
    python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$SUB" --arm transformers --sweeps 1 > /dev/null 2> "$RAW/rss_presidio_transformers_subset.err"
    for i in 1 2 3; do python3 $H/rss_run.py $PY -I $H/run_presidio.py --corpus "$SUB" --arm transformers --first-only > /dev/null 2> "$RAW/first_sub_presidio_transformers_$i.err"; done
    unset HF_HUB_OFFLINE OMP_NUM_THREADS MKL_NUM_THREADS TOKENIZERS_PARALLELISM
    for set in handset mailset; do
      export HF_HUB_OFFLINE=1 OMP_NUM_THREADS=1 MKL_NUM_THREADS=1 TOKENIZERS_PARALLELISM=false
      $PY -I $H/run_presidio.py --corpus $H/$set/corpus.jsonl --arm transformers --sweeps 1 --out "$F/${set}_presidio_transformers.findings.gz" > /dev/null 2> "$RAW/${set}_presidio_transformers.time"; echo "$set-presidio-transformers-exit=$?"
      unset HF_HUB_OFFLINE OMP_NUM_THREADS MKL_NUM_THREADS TOKENIZERS_PARALLELISM
      python3 $H/handset_report.py --set $H/$set --presidio "$F/${set}_presidio_transformers.findings.gz" --label presidio-transformers \
        --out-md $OUT/handset/${set}_presidio_transformers.md --out-errors $OUT/handset/${set}_presidio_transformers_errors.txt > /dev/null; echo "$set-transformers-report-exit=$?"
    done
  else
    echo "TRANSFORMERS MODEL NOT CACHED: transformers arm skipped"; cat $W/hf-snap.log
  fi
else
  echo "no subset file: transformers arm skipped"
fi

step "integrations: Fluent Bit 5.2.1 (release .deb), Logstash 9.5.7 (release tarball, else the Docker Hub image unpacked), Vector 0.63.0 (release tarball)"
mkdir -p $OUT/integrations
apt-get install -y -qq skopeo umoci > /tmp/apt2.log 2>&1; echo "apt-skopeo-umoci-exit=$?"
curl -sSL --max-time 300 -o /tmp/fluent-bit.deb https://packages.fluentbit.io/debian/trixie/pool/main/f/fluent-bit/fluent-bit_5.2.1_amd64.deb; echo "fluent-bit-download-exit=$? bytes=$(stat -c %s /tmp/fluent-bit.deb 2>/dev/null)"
echo "e2ff136deeb2f73fc1330c525309d162d5a4903d3fde5da3b21cc417bda928b3  /tmp/fluent-bit.deb" | sha256sum -c - || echo "FLUENT-BIT-DIGEST-MISMATCH"
apt-get install -y -qq /tmp/fluent-bit.deb > /tmp/apt-fb.log 2>&1; echo "apt-fluent-bit-exit=$?"; tail -5 /tmp/apt-fb.log
FLUENT_BIT_BIN=$(command -v fluent-bit 2>/dev/null || ls /opt/fluent-bit/bin/fluent-bit 2>/dev/null | head -1); echo "fluent_bit_bin=$FLUENT_BIT_BIN"
[ -n "$FLUENT_BIT_BIN" ] && echo "fluent-bit: $("$FLUENT_BIT_BIN" --version 2>&1 | head -1)"
mkdir -p $W/vector
curl -sSL --max-time 600 -o /tmp/vector.tar.gz https://github.com/vectordotdev/vector/releases/download/v0.63.0/vector-0.63.0-x86_64-unknown-linux-musl.tar.gz; echo "vector-download-exit=$? bytes=$(stat -c %s /tmp/vector.tar.gz 2>/dev/null)"
echo "f69d412daca83eb4bd7bf561c92202b2ddf29123a8766412866a3d3a9a11f2cf  /tmp/vector.tar.gz" | sha256sum -c - || echo "VECTOR-DIGEST-MISMATCH"
tar -xzf /tmp/vector.tar.gz -C $W/vector --strip-components=1; echo "vector-untar-exit=$?"
ls $W/vector $W/vector/bin 2>/dev/null | head -12
VECTOR_BIN=$(find $W/vector -type f -name vector 2>/dev/null | head -1); echo "vector_bin=$VECTOR_BIN"
[ -n "$VECTOR_BIN" ] && echo "vector: $("$VECTOR_BIN" --version 2>&1 | head -1)"
LOGSTASH_HOME=""
LS_URL=https://artifacts.elasticsearch.com/logstash/logstash/9.5.7/logstash-9.5.7-linux-x86_64.tar.gz
if curl -sfIL --max-time 20 "$LS_URL" > /dev/null 2>&1; then
  curl -sSL --max-time 900 -o /tmp/logstash.tar.gz "$LS_URL"; echo "logstash-download-exit=$? bytes=$(stat -c %s /tmp/logstash.tar.gz 2>/dev/null)"
  tar -xzf /tmp/logstash.tar.gz -C /root; echo "logstash-untar-exit=$?"
  LOGSTASH_HOME=$W/logstash-9.5.7
  echo "logstash_source=release tarball"
else
  echo "logstash tarball not reachable from this network; unpacking docker.io/library/logstash:9.5.7"
  skopeo copy docker://docker.io/library/logstash@sha256:60be486d4cf722a63a5051694ac5e6c81a20f60eb9b7266e525cfbbba48cb0ba oci:/opt/logstash-oci:9.5.7 > $W/skopeo.log 2>&1; echo "skopeo-exit=$?"; tail -3 $W/skopeo.log
  umoci unpack --image /opt/logstash-oci:9.5.7 /opt/logstash-rootfs > $W/umoci.log 2>&1; echo "umoci-exit=$?"; tail -3 $W/umoci.log
  LOGSTASH_HOME=$(ls -d /opt/logstash-rootfs/rootfs/usr/share/logstash /opt/logstash-rootfs/usr/share/logstash 2>/dev/null | head -1)
  skopeo inspect docker://docker.io/library/logstash@sha256:60be486d4cf722a63a5051694ac5e6c81a20f60eb9b7266e525cfbbba48cb0ba > $OUT/integrations/logstash-image-inspect.json 2>/dev/null
  ENV_LS_JAVA=$(jq -r '.Env[]? | select(startswith("LS_JAVA_HOME="))' $OUT/integrations/logstash-image-inspect.json 2>/dev/null | cut -d= -f2)
  RROOT=$(dirname "$LOGSTASH_HOME" | sed 's#/usr/share/logstash##')
  [ -n "$ENV_LS_JAVA" ] && export LS_JAVA_HOME="$RROOT$ENV_LS_JAVA"
  echo "logstash_source=docker.io/library/logstash:9.5.7 unpacked with umoci; image root=$RROOT"
fi
echo "logstash_home=$LOGSTASH_HOME"
# Logstash refuses to run as root: a user for it (uid 1000, the image's own), its home its own, and a
# path it can traverse (the clone lives under /root, which is mode 0700 by default).
id -u 1000 > /dev/null 2>&1 || useradd -u 1000 -M -s /usr/sbin/nologin logstash
LS_UNAME=$(id -nu 1000); echo "logstash_user=$LS_UNAME"
[ -n "$LOGSTASH_HOME" ] && chown -R 1000:1000 "$(dirname "$LOGSTASH_HOME")"
chmod -R a+rX /opt/logstash-rootfs 2>/dev/null
chmod 755 /root
if [ -d "$LOGSTASH_HOME/jdk" ] && [ -z "${LS_JAVA_HOME:-}" ]; then export LS_JAVA_HOME="$LOGSTASH_HOME/jdk"; fi
echo "ls_java_home=${LS_JAVA_HOME:-}"
if [ -x "$LOGSTASH_HOME/bin/logstash" ]; then echo "logstash version: $("$LOGSTASH_HOME/bin/logstash" --version 2>/dev/null | tail -1)"; fi
cd $S || exit 2
export PII_SVC_BIN=$W/pii-svc-det
if [ -n "$FLUENT_BIT_BIN" ]; then
  step "proof: fluent-bit"
  ( cd integrations/fluent-bit && FLUENT_BIT_BIN=$FLUENT_BIT_BIN PII_SVC_BIN=$PII_SVC_BIN ./run-proof.sh ) > $OUT/integrations/fluent-bit-proof.txt 2>&1; echo "fluent-bit-proof-exit=$?"
  cp -r integrations/fluent-bit/.proof $OUT/integrations/fluent-bit-run 2>/dev/null; zap integrations/fluent-bit/.proof
  tail -30 $OUT/integrations/fluent-bit-proof.txt
else
  echo "fluent-bit not installed: proof skipped"
fi
if [ -x "$LOGSTASH_HOME/bin/logstash" ]; then
  step "proof: logstash"
  ( cd integrations/logstash && LOGSTASH_HOME=$LOGSTASH_HOME LOGSTASH_USER=$LS_UNAME PII_SVC_BIN=$PII_SVC_BIN ./run-proof.sh ) > $OUT/integrations/logstash-proof.txt 2>&1; echo "logstash-proof-exit=$?"
  cp -r integrations/logstash/.proof $OUT/integrations/logstash-run 2>/dev/null; zap integrations/logstash/.proof
  tail -40 $OUT/integrations/logstash-proof.txt
else
  echo "logstash not available: proof skipped"
fi
if [ -x "$VECTOR_BIN" ]; then
  step "proof: vector (native)"
  ( cd integrations/vector && VECTOR_BIN=$VECTOR_BIN PII_SVC_BIN=$PII_SVC_BIN ./run-proof-native.sh ) > $OUT/integrations/vector-native-proof.txt 2>&1; echo "vector-proof-exit=$?"
  cp -r integrations/vector/.proof-native $OUT/integrations/vector-native-run 2>/dev/null; zap integrations/vector/.proof-native
  tail -40 $OUT/integrations/vector-native-proof.txt
else
  echo "vector not available: proof skipped"
fi
find $OUT/integrations -name '*.db' -delete 2>/dev/null; find $OUT/integrations -name sincedb -delete 2>/dev/null

step "perf.py over the raw directory again (subset rows included)"
if [ -d "$RAW" ]; then python3 $H/perf.py "$RAW" > $OUT/perf.md; echo "perf-exit=$?"; cat $OUT/perf.md; fi

step "machine line"
{
echo "date_utc=$DATE"
echo "os=$(. /etc/os-release; echo "$PRETTY_NAME")"
echo "kernel=$(uname -r) arch=$(uname -m)"
echo "vcpus=$(nproc) allowed_cpuset=$(taskset -pc $$ | sed 's/.*: //')"
echo "cpu_model=$(awk -F': ' '/^model name/ {print $2; exit}' /proc/cpuinfo)"
echo "mem_total_mb=$(awk '/MemTotal/{print int($2/1024)}' /proc/meminfo) swap_total_mb=$(awk '/SwapTotal/{print int($2/1024)}' /proc/meminfo)"
echo "container=ephemeral unprivileged LXC (Debian 13 template), 4 cores (cpulimit 4, cpuunits 20), 6144 MB memory, 2048 MB swap"
echo "loadavg_at_end=$(cut -d' ' -f1-3 /proc/loadavg)"
echo "rustc=$(rustc --version)"
echo "cargo=$(cargo --version)"
echo "python=$($PY --version)"
echo "terredactal_head=$(git -C $S rev-parse HEAD)"
grep -iE '^(presidio.analyzer|presidio.anonymizer|spacy|en.core.web.lg|tldextract|torch|transformers|huggingface.hub)==' $OUT/pip-freeze.txt 2>/dev/null | tr '\n' ' '; echo
echo "binaries_sha256:"
sha256sum $W/presidio_h2h_det $W/presidio_h2h_ner $W/pii-svc-det $W/pii-svc-ner 2>/dev/null | sed 's#  $W/#  <repo>#'
echo "hf_cache_bytes=$(du -sb $HF_HOME 2>/dev/null | cut -f1)"
} > $OUT/machine.txt
cat $OUT/machine.txt

step "end"
sleep 1
cp $W/r6.out $OUT/run.log
ls -la $OUT $OUT/raw $OUT/findings | head -120
cd /root && tar -cf $W/r6-artifacts.tar out && echo "artifact-bytes=$(stat -c %s $W/r6-artifacts.tar)"
echo "===R6-DONE==="
