#!/bin/bash
# build.sh COMMIT: the trainers of rel-shared-cuda-0102, one core, niced
set -e
mkdir -p ~/agent-runs/rel-shared/{bin,chk,run}; cd ~/agent-runs/rel-shared
[ "$(df --output=avail -BG / | tail -1 | tr -dc 0-9)" -ge 27 ] || { echo "disk"; exit 1; }
[ -d src ] || git clone -q --depth 1 --branch rel-shared-cuda-0102 https://github.com/dukky/rustduck.git src
cd src; git fetch -q --depth 1 origin rel-shared-cuda-0102; git checkout -q --detach FETCH_HEAD; git log --oneline -1
[ "$(git rev-parse --short=8 HEAD)" = "$1" ] || { echo "the branch is not at $1"; exit 1; }
export PATH=$HOME/cuda-12.8/bin:$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/agent-runs/rel-shared/tgt CARGO_BUILD_JOBS=1
for t in nnue-trainer nnue-trainer-cuda; do nice -n 19 taskset -c 7 cargo build --release --locked --manifest-path tools/$t/Cargo.toml > ../$t.log 2>&1 || { tail -40 ../$t.log; exit 1; }; cp --remove-destination ../tgt/release/$t ../bin/; done
echo "$1" > ../bin/commit; echo BUILD_END
