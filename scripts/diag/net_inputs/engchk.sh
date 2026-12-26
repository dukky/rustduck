#!/bin/bash
# engchk.sh NET "TRAINER ARGS" NAME: the games engine with NET and its rows in one file: 2,000 evaluations against the trainer, then the bench. One thread.
cd ~/agent-runs/net-inputs || exit 1
net=$(realpath "$1"); W=$PWD/eng-$3; T=$PWD/bin/nnue-trainer; x=$net.rel; [ -s $x ] || x=$net.thr
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=1 RUST_TEST_THREADS=1 RUSTFLAGS="-C target-cpu=native"
[ -d gsrc ] || git clone -q --shared ~/dev/rustduck gsrc
(cd gsrc && git fetch -q https://github.com/dukky/rustduck.git games-kb64-a-1223 && git fetch -q ../eng.bundle net-inputs-games-1226 && git checkout -q FETCH_HEAD && git log -1 --oneline &&
 python3 scripts/head_check.py --jobs 1 --net "$net" --rows "$x" --hidden 1536 --h1 32 --king-buckets kb64-a --records ~/rustduck-data/val-g19.bin --n 2000 --trainer $T --trainer-args="$2" --workdir "$W") || { say "ENGINE $3 FAILED"; exit 1; }
b=$("$W/target/release/rustduck" bench | grep -oE '^[0-9]+ nodes' | tail -1 | tr -dc 0-9); rm -rf "$W"
[ -n "$b" ] || { say "ENGINE $3 FAILED: no bench"; exit 1; }
say "ENGINE $3 OK engine=$(git -C gsrc rev-parse HEAD) bench=$b sha256=$(cat "$net" "$x" | sha256sum | cut -c1-64)"
