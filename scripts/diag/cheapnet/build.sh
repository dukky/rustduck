#!/bin/bash
# build.sh COMMIT: the trainers of cheap-trainer-1230, output head of the shipped net (first layer 16), in ~/agent-runs/cheap. No card.
set -e
cd ~/agent-runs/cheap; mkdir -p bin16 chk run
[ -d src ] || git clone -q https://github.com/dukky/rustduck.git src
cd src; git fetch -q origin cheap-trainer-1230; git checkout -q --detach "$1"; git log --oneline -1
export PATH=$HOME/cuda-12.8/bin:$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/agent-runs/cheap/tgt CARGO_BUILD_JOBS=3
for t in nnue-trainer nnue-trainer-cuda; do nice -n 19 taskset -c 0-3,8-11 cargo build --release --locked --manifest-path tools/$t/Cargo.toml > ../$t.log 2>&1; cp ../tgt/release/$t ../bin16/; done
cp scripts/diag/cheapnet/{run,check,warm768,arm}.sh ..; cd ..
python3 -c '
import json,os
for f,size,_ in json.load(open(os.path.expanduser("~/agent-runs/net-heads/pin-both.json")))["chain"]: print(size,f)' > chain.sizes
sha256sum bin16/* ~/agent-runs/xray/bin16/nnue-trainer-cuda ~/agent-runs/net-heads/bin16/nnue-trainer{,-cuda} ~/agent-runs/rel-full/warm1024/{net/net.bin,chain.args} chain.sizes ~/agent-runs/net-data/arms/control ~/rustduck-data/val-g13.bin check.sh run.sh warm768.sh arm.sh > inputs.sha; echo BUILD_END
