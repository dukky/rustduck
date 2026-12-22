#!/bin/bash
# Correctness of the MCTS engine with several threads (dukky/engine-learning, branches threads-lead and threads-speed) on 4 vCPUs, 22 Dec 2026.
# Shard 0: all tests, the CPU gate with both NNUEs, simulations per second at 1, 2 and 4 threads (a look, not a measurement).
# Shard 1: race detector over the tests of the shared tree and over real searches with 2, 4 and 12 threads.
# Shard 2: legality, simulation counts and memory over long games at 2, 4 and 12 threads; clock games against an anchor.
# Shards 3-5: the same for branch threads-speed.
# QUICK=1: a few minutes of everything (to try the script).
set -eo pipefail
R=$PWD; S=${SHARD:-0}; [ $S -lt 3 ] || { S=$((S - 3)); BRANCH=threads-speed; }; H=$R/scripts/diag/mcts-smp; mkdir -p out work; cd work; W=$PWD
q() { [ -n "$QUICK" ] && echo "$1" || echo "$2"; }
export CARGO_TERM_COLOR=never RUSTFLAGS="-C target-cpu=x86-64-v3"
[ -d el ] || git clone -q --branch ${BRANCH:-threads-lead} https://github.com/dukky/engine-learning el
[ -z "$EL" ] || git -C el checkout -q "$EL"
git -C el log --oneline -1
G=el/experiments/gumbel-search; NETS=$PWD/el/experiments/t80-bootstrap/nets; NN=el/experiments/chesscore-nnue
nnue() {
  curl -fsSL -o $NN/net/nnue.bin "https://raw.githubusercontent.com/dukky/rustduck/$1/net/nnue.bin"
  echo "$2  $NN/net/nnue.bin" | md5sum -c; touch $NN/src/lib.rs
}
build() { cargo build --release --quiet --manifest-path $G/Cargo.toml --bin mcts_uci 2> build.log || { tail -30 build.log; exit 1; }; cp $G/target/release/mcts_uci "$1"; }
nnue cc39ca13c7a08c4fe1b486d5b1133f32e879887c 3eb4bf08f6136d78f61c6a3077b9324e; build uci-new
export PIP_BREAK_SYSTEM_PACKAGES=1
PY=python3; export PYTHONPATH=$W/pylib
python3 -c 'import chess' 2>/dev/null || python3 -m pip -q install --target "$W/pylib" chess || { mkdir -p pylib; curl -fsSL https://codeload.github.com/niklasf/python-chess/tar.gz/refs/tags/v1.11.2 | tar xz; cp -r python-chess-1.11.2/chess pylib/; }
OPTS="MCTS_NET=$NETS/p1b.mcn MCTS_VNET=$NETS/v1.mcn MCTS_QMODE=1 MCTS_ROOTPUCT=1 MCTS_NRESOLVE=1 MCTS_NNUE_SCALE=309"
nproc; grep -m1 'model name' /proc/cpuinfo
case $S in
0)
  (cd el/experiments/chesscore && cargo build --release --quiet --bin perft_bench 2> /dev/null); P=el/experiments/chesscore/target/release/perft_bench
  GATE_NNUE=cc39ca13 python3 $G/match/gate.py ./uci-new $P $NETS
  nnue c4d48286b90a31033ba9aa671cbacca7b1499fd3 f4c51e836044d3ae2186b06559ae5002; build uci-old
  python3 $G/match/gate.py ./uci-old $P $NETS
  cargo test --release --manifest-path $G/Cargo.toml -- --nocapture 2>&1 | grep -E '^test |threads:|panicked|^error' | tee "$R/out/tests.txt"
  for t in 1 2 4 1 2 4 1 2 4; do echo "threads $t: $(env $OPTS MCTS_EARLYSTOP=0 MCTS_THREADS=$t ./uci-new bench $(q 4000 60000) | tail -1)"; done ;;
1)
  rustup component add rust-src > /dev/null 2>&1
  T=x86_64-unknown-linux-gnu; export RUSTC_BOOTSTRAP=1 RUSTFLAGS="-C target-cpu=x86-64-v3 -Zsanitizer=thread" TSAN_OPTIONS="halt_on_error=0 exitcode=0"
  b="cargo test --release --quiet -Zbuild-std --target $T --manifest-path $G/Cargo.toml --lib --"
  $b $(q par::tests::totals mcts::par) --skip memory_stays 2>&1 | grep -v '^warning' > "$R/out/tsan-tests.txt" || true
  echo "tests: $(grep -c 'WARNING: ThreadSanitizer' "$R/out/tsan-tests.txt" || true) races"; grep '^test result' "$R/out/tsan-tests.txt"
  cargo build --release --quiet -Zbuild-std --target $T --manifest-path $G/Cargo.toml --bin mcts_uci 2> /dev/null
  E=$G/target/$T/release/mcts_uci
  for t in 2 4 12; do
    $PY $H/check.py $E $NETS $t $(q 8 32) 4000 LOG=$R/out/tsan-$t.txt | cut -c1-400
    echo "T=$t: $(grep -c 'WARNING: ThreadSanitizer' "$R/out/tsan-$t.txt" || true) races"
  done ;;
2)
  for t in 2 4 12; do
    $PY $H/check.py ./uci-new $NETS $t $(q 16 240) 40000 MCTS_EARLYSTOP=0
    $PY $H/check.py ./uci-new $NETS $t $(q 16 240) 40000 MCTS_CACHE=20000
  done | tee "$R/out/check.txt"
  git clone -q --depth 1 --branch v30.0 https://github.com/mhouppin/stash-bot.git stash
  CFLAGS=-Wno-discarded-qualifiers make -C stash/src -j4 EXE=anchor > /dev/null 2>&1; cp stash/src/anchor anchor
  (cd $G && $PY match/tc_match.py --a "env $OPTS MCTS_THREADS=4 $W/uci-new" --b "$W/anchor" --tc $(q 2+0.02 10+0.1) \
    --openings ../t80-bootstrap/openings-t80.txt --pairs $(q 1 10) --concurrency 1 --jsonl "$R/out/clock.jsonl") | tail -3
  python3 - "$R/out/clock.jsonl" <<'X'
import collections, json, sys
r = [json.loads(l) for l in open(sys.argv[1])]
print(len(r), "games", collections.Counter((x["reason"], x["res_a"]) for x in r if x["reason"] == "time" or "illegal" in x["reason"]), "clock left (ours, anchor)", [(x["clock_left"]["a"], x["clock_left"]["b"]) for x in r][:8])
X
  ;;
esac
