#!/bin/bash
# the CPU trainer of net-pairs-0101 at a commit, the independent reference
set -e
cd ~/agent-runs/rel-shared; mkdir -p np; cd np; [ -d .git ] || git init -q; git fetch -q --depth 1 https://github.com/dukky/rustduck.git "$1"; git checkout -q --detach FETCH_HEAD; git log --oneline -1
export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/agent-runs/rel-shared/tgt-np CARGO_BUILD_JOBS=1
nice -n 19 taskset -c 7 cargo build --release --locked --manifest-path tools/nnue-trainer/Cargo.toml > ../np.log 2>&1; cp ../tgt-np/release/nnue-trainer ../bin/np-trainer; echo NP_END
