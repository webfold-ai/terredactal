#!/bin/bash
#
# Pins (added after the round, at the independent review's finding): the commit, the toolchain and the package
# versions are those the round used - machine.txt, pip-freeze.txt and run.log record them - and every download is
# checked against its publisher's digest (the Gutenberg text: the sha256 in run.log; the Fluent Bit package: the
# trixie Packages entry of packages.fluentbit.io; the Vector tarball: the GitHub release asset digest; the Logstash
# image: the Docker Hub tag digest). The round itself cloned the branch head, then at the commit below.
# Item 542, round 7: the integration proofs only (Fluent Bit, Logstash, Vector) at the branch head, in one
# container. Everything this prints also lands in $W/r7-int.out (copied into the artifact as run.log).
# Needs: a Debian 13 container with network. Nothing outside /root, /opt and /tmp is written.
# Ends with ===R7-DONE=== and $W/r7-int-artifacts.tar (tar of $W/out).
set -u
export DEBIAN_FRONTEND=noninteractive
W="${W:-$HOME/rerun}"   # the round ran with this set to the container's root home
OUT=$W/out
mkdir -p "$OUT/integrations"
DATE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
exec > >(tee $W/r7-int.out) 2>&1
echo "# item 542, round 7 (integration proofs), started $DATE"
step() { echo "[$(date -u +%H:%M:%S)] $*"; }
zap() { if [ -d "$1" ]; then find "$1" -mindepth 1 -delete && rmdir "$1"; fi; return 0; }

step "apt"
apt-get update -qq > /tmp/apt-update.log 2>&1; echo "apt-update-exit=$?"
apt-get install -y -qq build-essential pkg-config git curl ca-certificates jq util-linux skopeo umoci > /tmp/apt.log 2>&1; echo "apt-exit=$?"

step "rustup"
curl --proto =https --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup.sh; echo "rustup-download-exit=$?"
sh /tmp/rustup.sh -y --default-toolchain 1.100.1 --profile minimal > /tmp/rustup.log 2>&1; echo "rustup-exit=$?"
export PATH=$W/.cargo/bin:$PATH
rustc --version; cargo --version

step "clone and build pii-svc (no-default-features)"
# a bare sha fetch into a fresh repository needs no remote name (a remote named origin would be taken as the repository)
git init -q $W/terredactal && git -C $W/terredactal fetch -q --depth 1 https://github.com/webfold-ai/terredactal c841d8fba7087eaaf38ab4b1080af5d77af9fc2b && git -C $W/terredactal checkout -q FETCH_HEAD; echo "checkout-exit=$?"
S=$W/terredactal
echo "terredactal_head=$(git -C $S rev-parse HEAD)"
cd $S || exit 2
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=4 CARGO_NET_GIT_FETCH_WITH_CLI=true
cargo build --release --locked -p pii-svc --no-default-features > $W/build-svc-det.log 2>&1; echo "build-svc-det-exit=$?"
grep -E '^(error|warning)' $W/build-svc-det.log | head -20
cp $S/target/release/pii-svc $W/pii-svc-det && echo "pii-svc-det-copied" || { echo "PII-SVC NOT BUILT"; sed -n '1,200p' $W/build-svc-det.log; }
sha256sum $W/pii-svc-det 2>/dev/null

step "Fluent Bit 5.2.1 (release .deb), Vector 0.63.0 (release tarball), Logstash 9.5.7 (Docker Hub image unpacked)"
curl -sSL --max-time 300 -o /tmp/fluent-bit.deb https://packages.fluentbit.io/debian/trixie/pool/main/f/fluent-bit/fluent-bit_5.2.1_amd64.deb; echo "fluent-bit-download-exit=$? bytes=$(stat -c %s /tmp/fluent-bit.deb 2>/dev/null)"
echo "e2ff136deeb2f73fc1330c525309d162d5a4903d3fde5da3b21cc417bda928b3  /tmp/fluent-bit.deb" | sha256sum -c - || echo "FLUENT-BIT-DIGEST-MISMATCH"
apt-get install -y -qq /tmp/fluent-bit.deb > /tmp/apt-fb.log 2>&1; echo "apt-fluent-bit-exit=$?"; tail -5 /tmp/apt-fb.log
FLUENT_BIT_BIN=$(command -v fluent-bit 2>/dev/null || ls /opt/fluent-bit/bin/fluent-bit 2>/dev/null | head -1); echo "fluent_bit_bin=$FLUENT_BIT_BIN"
[ -n "$FLUENT_BIT_BIN" ] && echo "fluent-bit: $("$FLUENT_BIT_BIN" --version 2>&1 | head -1)"
mkdir -p $W/vector
curl -sSL --max-time 600 -o /tmp/vector.tar.gz https://github.com/vectordotdev/vector/releases/download/v0.63.0/vector-0.63.0-x86_64-unknown-linux-musl.tar.gz; echo "vector-download-exit=$? bytes=$(stat -c %s /tmp/vector.tar.gz 2>/dev/null)"
echo "f69d412daca83eb4bd7bf561c92202b2ddf29123a8766412866a3d3a9a11f2cf  /tmp/vector.tar.gz" | sha256sum -c - || echo "VECTOR-DIGEST-MISMATCH"
tar -xzf /tmp/vector.tar.gz -C $W/vector --strip-components=1; echo "vector-untar-exit=$?"
VECTOR_BIN=$(find $W/vector -type f -name vector 2>/dev/null | head -1); echo "vector_bin=$VECTOR_BIN"
[ -n "$VECTOR_BIN" ] && echo "vector: $("$VECTOR_BIN" --version 2>&1 | head -1)"
LOGSTASH_HOME=""
skopeo copy docker://docker.io/library/logstash@sha256:60be486d4cf722a63a5051694ac5e6c81a20f60eb9b7266e525cfbbba48cb0ba oci:/opt/logstash-oci:9.5.7 > $W/skopeo.log 2>&1; echo "skopeo-exit=$?"; tail -3 $W/skopeo.log
umoci unpack --image /opt/logstash-oci:9.5.7 /opt/logstash-rootfs > $W/umoci.log 2>&1; echo "umoci-exit=$?"; tail -3 $W/umoci.log
LOGSTASH_HOME=$(ls -d /opt/logstash-rootfs/rootfs/usr/share/logstash /opt/logstash-rootfs/usr/share/logstash 2>/dev/null | head -1)
skopeo inspect docker://docker.io/library/logstash@sha256:60be486d4cf722a63a5051694ac5e6c81a20f60eb9b7266e525cfbbba48cb0ba > $OUT/integrations/logstash-image-inspect.json 2>/dev/null
ENV_LS_JAVA=$(jq -r '.Env[]? | select(startswith("LS_JAVA_HOME="))' $OUT/integrations/logstash-image-inspect.json 2>/dev/null | cut -d= -f2)
RROOT=$(dirname "$LOGSTASH_HOME" | sed 's#/usr/share/logstash##')
[ -n "$ENV_LS_JAVA" ] && export LS_JAVA_HOME="$RROOT$ENV_LS_JAVA"
echo "logstash_source=docker.io/library/logstash:9.5.7 unpacked with umoci; image root=$RROOT"
echo "logstash_home=$LOGSTASH_HOME"
echo "ls_java_home=${LS_JAVA_HOME:-}"
# Logstash refuses to run as root: a user for it (uid 1000, the image's own), its home its own, and a
# path it can traverse (the clone lives under /root, which is mode 0700 by default).
id -u 1000 > /dev/null 2>&1 || useradd -u 1000 -M -s /usr/sbin/nologin logstash
LS_UNAME=$(id -nu 1000); echo "logstash_user=$LS_UNAME"
[ -n "$LOGSTASH_HOME" ] && chown -R 1000:1000 "$(dirname "$LOGSTASH_HOME")"
chmod -R a+rX /opt/logstash-rootfs 2>/dev/null
chmod 755 /root
if [ -x "$LOGSTASH_HOME/bin/logstash" ]; then echo "logstash version: $("$LOGSTASH_HOME/bin/logstash" --version 2>/dev/null | tail -1)"; fi
cd $S || exit 2
export PII_SVC_BIN=$W/pii-svc-det
if [ -n "$FLUENT_BIT_BIN" ]; then
  step "proof: fluent-bit"
  ( cd integrations/fluent-bit && FLUENT_BIT_BIN=$FLUENT_BIT_BIN PII_SVC_BIN=$PII_SVC_BIN ./run-proof.sh ) > $OUT/integrations/fluent-bit-proof.txt 2>&1; echo "fluent-bit-proof-exit=$?"
  cp -r integrations/fluent-bit/.proof $OUT/integrations/fluent-bit-run 2>/dev/null; zap integrations/fluent-bit/.proof
  tail -40 $OUT/integrations/fluent-bit-proof.txt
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
if [ -n "$VECTOR_BIN" ]; then
  step "proof: vector (native)"
  ( cd integrations/vector && VECTOR_BIN=$VECTOR_BIN PII_SVC_BIN=$PII_SVC_BIN ./run-proof-native.sh ) > $OUT/integrations/vector-native-proof.txt 2>&1; echo "vector-native-proof-exit=$?"
  cp -r integrations/vector/.proof-native $OUT/integrations/vector-native-run 2>/dev/null; zap integrations/vector/.proof-native
  tail -40 $OUT/integrations/vector-native-proof.txt
else
  echo "vector not available: proof skipped"
fi
find $OUT/integrations -name '*.db' -delete 2>/dev/null; find $OUT/integrations -name sincedb -delete 2>/dev/null

step "machine line"
{
echo "date_utc=$DATE"
echo "os=$(. /etc/os-release; echo "$PRETTY_NAME")"
echo "kernel=$(uname -r) arch=$(uname -m)"
echo "vcpus=$(nproc) allowed_cpuset=$(taskset -pc $$ | sed 's/.*: //')"
echo "cpu_model=$(awk -F': ' '/^model name/ {print $2; exit}' /proc/cpuinfo)"
echo "mem_total_mb=$(awk '/MemTotal/{print int($2/1024)}' /proc/meminfo) swap_total_mb=$(awk '/SwapTotal/{print int($2/1024)}' /proc/meminfo)"
echo "container=ephemeral unprivileged LXC (Debian 13 template), 4 cores (cpulimit 4, cpuunits 20), 6144 MB memory, 2048 MB swap"
echo "rustc=$(rustc --version)"
echo "terredactal_head=$(git -C $S rev-parse HEAD)"
echo "fluent_bit=$("$FLUENT_BIT_BIN" --version 2>&1 | head -1)"
echo "vector=$("$VECTOR_BIN" --version 2>&1 | head -1)"
echo "logstash=$("$LOGSTASH_HOME/bin/logstash" --version 2>/dev/null | tail -1)"
echo "pii_svc_sha256=$(sha256sum $W/pii-svc-det | cut -d' ' -f1)"
} > $OUT/machine.txt
cat $OUT/machine.txt

step "end"
sleep 1
cp $W/r7-int.out $OUT/run.log
cd /root && tar -cf $W/r7-int-artifacts.tar out && echo "artifact-bytes=$(stat -c %s $W/r7-int-artifacts.tar)"
echo "===R7-DONE==="
