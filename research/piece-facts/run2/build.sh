#!/bin/bash
# commit-check: no training: builds and tests for one 1/10 net (docs/piece-facts.md)
# build.sh COMMIT: the trainers of piece-narrow-0102, the engine's tests (AVX-512 and AVX2) built around a net of this shape with rows of zeros; then the tests.
cd ~/agent-runs/piece-narrow || exit 1; mkdir -p bin16 chk run nets; rm -f build.done
export PATH=$HOME/cuda-12.8/bin:$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=$HOME/agent-runs/piece-narrow/tgt
N="nice -n 19 taskset -c 4-7"; die() { echo "BUILD FAILED: $*" | tee build.done; exit 1; }
cd src; git fetch -q --depth 1 origin piece-narrow-0102 && git checkout -q --detach FETCH_HEAD; [ "$(git rev-parse --short=8 HEAD)" = "$1" ] || die "the branch is not at $1"; git log --oneline -1
# net/ as committed for make_net.py
git checkout -q -- net; python3 -I ../rf.py ../nets/pc0.bin || die rf
for t in nnue-trainer nnue-trainer-cuda; do RUSTFLAGS="-C target-cpu=native" $N cargo build --release --locked --manifest-path tools/$t/Cargo.toml > ../$t.log 2>&1 || die $t; cp ../tgt/release/$t ../bin16/; done
RUSTFLAGS="-C target-cpu=native" $N cargo test --release --locked --manifest-path tools/nnue-trainer/Cargo.toml rel -- --test-threads 2 2>&1 | grep -E "FAILED|panicked|^test result: .* [1-9][0-9]* passed" | sed 's/^/trainer: /'
cp ../nets/pc0.bin net/nnue.bin; : > net/rel.bin
for cpu in native haswell; do
  b=$(RUSTFLAGS="-C target-cpu=$cpu" $N cargo test --release --no-run 2>&1 | grep -oE "release/deps/rustduck-[0-9a-f]+" | head -1); [ -n "$b" ] || die "engine tests, $cpu"; cp ../tgt/$b ../bin16/engine-tests-$cpu
  off=X=1; [ $cpu = haswell ] && off=RUSTDUCK_NO_AVX512=1
  env $off $N ../bin16/engine-tests-$cpu --test-threads 2 2>&1 | grep -E "FAILED|panicked|^test result|no lane" | sed "s/^/engine, $cpu: /"
done
git checkout -q -- net; cd ..; bash pin.sh || die pins
echo BUILT | tee build.done
