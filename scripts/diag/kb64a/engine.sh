#!/bin/bash
# GitHub agent job: kb64a-engine-1223 against its base on main, on every instruction set this runner has, and NEON under emulation (shard 0).
# Never fails: results are in out/.
mkdir -p out; O=$PWD/out; Q='printf "evalhash\nbench\nperfttest\nselftest 200\nquit\n"'
exec > "$O/engine.log" 2>&1
git fetch -q --depth 2 https://github.com/dukky/rustduck.git kb64a-engine-1223; git worktree add -q --detach new FETCH_HEAD; git worktree add -q --detach old FETCH_HEAD~1
git -C new log -1 --oneline; git -C old log -1 --oneline; grep -m1 "model name" /proc/cpuinfo
show() { grep -E "Eval hash|NNUE hash|hash|Nodes searched|NNUE SIMD|passed|FAIL|fail" | grep -v "^info depth"; }
for flags in "" "-C target-cpu=x86-64-v3" "-C target-cpu=native"; do for d in old new; do
  (cd $d; RUSTFLAGS="$flags" CARGO_TARGET_DIR=$PWD/t cargo build --release 2>&1 | grep -E "^error|warning: unused"; for no in "" 1; do echo "== $d [$flags] NO_AVX512=$no"; (eval $Q) | env ${no:+RUSTDUCK_NO_AVX512=1} t/release/rustduck | show; done)
done; done
for flags in "" "-C target-cpu=x86-64-v3" "-C target-cpu=native"; do for no in "" 1; do echo "== tests [$flags] NO_AVX512=$no"; (cd new; env ${no:+RUSTDUCK_NO_AVX512=1} RUSTFLAGS="$flags" CARGO_TARGET_DIR=$PWD/t cargo test --release 2>&1 | grep -E "^test result|FAILED|panicked|^error"); done; done
for f in "" "--features h1-32"; do echo "== trainer $f"; (cd new; cargo test --release $f --manifest-path tools/nnue-trainer/Cargo.toml 2>&1 | grep -E "^test result|FAILED|panicked|^error"); done
(cd new; python3 scripts/test_netloop.py 2>&1 | tail -2)
if [ "$SHARD" = 0 ]; then
  sudo apt-get update -qq; sudo apt-get install -y -qq qemu-user gcc-aarch64-linux-gnu > /dev/null; rustup target add aarch64-unknown-linux-gnu
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -L /usr/aarch64-linux-gnu"
  for d in old new; do echo "== NEON $d"; (cd $d; cargo build --release --target aarch64-unknown-linux-gnu 2>&1 | grep -E "^error"; (eval $Q) | qemu-aarch64 -L /usr/aarch64-linux-gnu target/aarch64-unknown-linux-gnu/release/rustduck | show); done
  echo "== NEON tests"; (cd new; timeout 1500 cargo test --release --target aarch64-unknown-linux-gnu 2>&1 | grep -E "^test result|FAILED|panicked|^error")
fi
echo ENGINEDONE; exit 0
