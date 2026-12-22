#!/bin/bash
# agent-job.yml script: plain and PGO x86-64-v3 builds of this commit, timed on this runner. Rule: diag/pgo/RULE.txt
set -eo pipefail
exec > >(tee out/log.txt) 2>&1
lscpu | grep 'Model name'; rustc -V; export RUSTFLAGS="-C target-cpu=x86-64-v3"
cargo build --release -q 2>/dev/null; cp target/release/rustduck plain; rm -rf target/release
if PGO_REQUIRE_ALL=1 PGO_REFERENCE=plain bash scripts/build-pgo.sh pgo 2> pgo.err; then echo RELEASE-TYPE
else grep refusing pgo.err || { tail -30 pgo.err; exit 1; }; echo OWN-PROFILE; PGO_REFERENCE=plain bash scripts/build-pgo.sh pgo 2>&1 | grep -v warning | tail -40; fi
grep build-pgo pgo.err || true
strip plain pgo 2>/dev/null || true; ls -l plain pgo; paths=default; grep -qw avx512bw /proc/cpuinfo && paths=default,avx2
LIMIT_MIN=30 python3 diag/pgo/wall.py ./plain ./pgo 60 1 out/wall.json $paths
grep -qw avx512bw /proc/cpuinfo && xz -T0 -1 -k plain pgo && mv plain.xz pgo.xz out/ || true
