#!/bin/bash
# Fixed-node self-play, one shard of an agent job (22 Dec 2026):
# - MCTS (dukky/engine-learning, branch mcts-threads): K simulations in flight on one core
#   against one, equal simulations per move = what tree-parallel search loses with K threads;
# - Rustduck (this ref): 2, 4 and 8 times 100k nodes against 100k = what more time is worth.
# Results: out/<match>-<shard>.log (fastchess, pentanomial counts). SCALE=n divides the games by n.
# Each fastchess is single-game; 4 run at a time.
set -eo pipefail
R=$PWD; S=${SHARD:-0}; mkdir -p out work; cd work
export RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TERM_COLOR=never
[ -d el ] || git clone -q --depth 1 --branch mcts-threads https://github.com/dukky/engine-learning el
[ -f el/experiments/chesscore-nnue/net/nnue.bin ] || curl -fsSL -o el/experiments/chesscore-nnue/net/nnue.bin https://raw.githubusercontent.com/dukky/rustduck/c4d48286b90a31033ba9aa671cbacca7b1499fd3/net/nnue.bin
echo "f4c51e836044d3ae2186b06559ae5002  el/experiments/chesscore-nnue/net/nnue.bin" | md5sum -c
cargo build --release --quiet --manifest-path el/experiments/gumbel-search/Cargo.toml --bin mcts_uci 2> build1.log || { tail -30 build1.log; exit 1; }
cargo build --release --quiet --manifest-path "$R/Cargo.toml" 2> build2.log || { tail -30 build2.log; exit 1; }
if [ ! -x fastchess ]; then
  curl -fsSL -o fc.tar https://github.com/Disservin/fastchess/releases/download/v1.8.2-alpha/fastchess-linux-x86-64.tar
  mkdir -p fc && tar -xf fc.tar -C fc && install -m 755 "$(find fc -type f -name fastchess | head -1)" fastchess
  curl -fsSL -o book.zip https://github.com/official-stockfish/books/raw/master/UHO_Lichess_4852_v1.epd.zip
  python3 -m zipfile -e book.zip .
fi
cat > mcts.sh <<X
#!/bin/bash
export MCTS_NET=$PWD/el/experiments/t80-bootstrap/nets/p1.mcn MCTS_VNET=$PWD/el/experiments/t80-bootstrap/nets/v1.mcn
export MCTS_QMODE=1 MCTS_ROOTPUCT=1 MCTS_PAR=1 MCTS_INFLIGHT=\${1:-1}
exec $PWD/el/experiments/gumbel-search/target/release/mcts_uci
X
chmod +x mcts.sh
git -C el log --oneline -1; git -C "$R" log --oneline -1
# match FILE GAMES OPENING-SEED "engine A" "engine B" [adjudication]
match() {
  local n=$(($2 / ${SCALE:-1} / 2)); [ $n -ge 1 ] || n=1
  timeout ${LIMIT_S:-2900} ./fastchess -engine name=A $4 -engine name=B $5 -each proto=uci tc=inf option.Hash=${HASH:-64} \
    -openings file=UHO_Lichess_4852_v1.epd format=epd order=random -srand $(($3 + 100 * S)) -repeat -rounds $n -concurrency 1 $6 \
    -recover -ratinginterval 5 -pgnout file="$1-$S.pgn" > "$R/out/$1-$S.log" 2>&1 || echo "$1 stopped early" >> "$R/out/$1-$S.log"
  echo "$1: $(grep 'Ptnml(0-2)' "$R/out/$1-$S.log" | tail -1)"
}
export -f match; export S R
RD="cmd=$R/target/release/rustduck"; M="cmd=$PWD/mcts.sh"
ADJ="-draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600"
xargs -d '\n' -P ${PROCS:-4} -I{} bash -c 'match {}' <<X
mcts-fly12-64k-a ${G5:-20} 5000 "$M args=12 nodes=64000" "$M args=1 nodes=64000" ""
mcts-fly12-64k-b ${G5:-20} 5001 "$M args=12 nodes=64000" "$M args=1 nodes=64000" ""
rd-8x-a ${G6:-20} 3000 "$RD nodes=800000" "$RD nodes=100000" "$ADJ"
rd-8x-b ${G6:-20} 3001 "$RD nodes=800000" "$RD nodes=100000" "$ADJ"
rd-4x-a ${G3:-50} 3002 "$RD nodes=400000" "$RD nodes=100000" "$ADJ"
mcts-fly12-16k-a ${G1:-50} 1000 "$M args=12 nodes=16000" "$M args=1 nodes=16000" ""
mcts-fly4-16k-a ${G2:-50} 1000 "$M args=4 nodes=16000" "$M args=1 nodes=16000" ""
rd-2x-a ${G4:-50} 3003 "$RD nodes=200000" "$RD nodes=100000" "$ADJ"
X
nproc; grep -m1 'model name' /proc/cpuinfo
