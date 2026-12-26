#!/bin/bash
# net_data_engine.sh ARM [NET]: engine 54b8bd2b (branch games-kb64-a-1223, the engine of the net-mix games) with this net: 2,000 evaluations against
# the trainer, then the bench. A plain 1/10 net is 151 MB and its weights do not fit 8 bits, so it goes to OpenBench as a network, not into a branch.
# Desktop, one thread. Ends with "ENGINE <arm> engine=... bench=... sha256=... network=..." in run.log, or "ENGINE <arm> FAILED".
cd ~/agent-runs/net-data || exit 1
a=$1; net=${2:-$PWD/run/$a/net.bin}; E=54b8bd2b82dd6ef03ec084f932ff65ba5670ca76; W=$PWD/eng-$a
export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 RUSTFLAGS="-C target-cpu=native"
end() { rm -rf "$W"; echo "$(date -u +%FT%TZ) ENGINE $a $*" | tee -a run.log; exit; }
[ -d esrc ] || git clone -q --shared ~/dev/rustduck esrc
(cd esrc && { git cat-file -e $E 2>/dev/null || git fetch -q https://github.com/dukky/rustduck.git games-kb64-a-1223; } && git checkout -q $E) || end "FAILED: no engine source"
(cd esrc && python3 scripts/head_check.py --jobs 1 --net "$net" --hidden 1536 --h1 32 --king-buckets kb64-a --records ~/rustduck-data/val-g19.bin --n 2000 \
  --trainer ~/agent-runs/net-data/bin/nd-eval --workdir "$W") || end "FAILED: head_check"
b=$(cd "$W" && ./target/release/rustduck bench | grep -oE '^[0-9]+ nodes' | tail -1 | tr -dc 0-9)
[ -n "$b" ] || end "FAILED: no bench"
h=$(sha256sum < "$net" | cut -c1-64); end "engine=$E bench=$b sha256=$h network=$(echo ${h:0:8} | tr a-f A-F)"
