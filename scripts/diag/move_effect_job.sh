#!/bin/bash
# Fixed-node self-play of the move-effect prototype (branch sp-blind) for agent-job.yml: every shard plays
# all arms at once, one process each, against the same build with the arm's options off. Results: out/*.txt.
# MINUTES caps the play time (default 44); NODES per move for both sides.
set -euo pipefail
MINUTES=${MINUTES:-44}; NODES=${NODES:-25000}; SHARD=${SHARD:-0}; WORK=${WORK:-$PWD/job}; OUT=$PWD/out
mkdir -p "$WORK" "$OUT"
if [ ! -x "$WORK/engine" ]; then
  RUSTFLAGS="-C target-cpu=x86-64-v3" cargo build --release --features tune
  cp target/release/rustduck "$WORK/engine"
fi
cd "$WORK"
if [ ! -x fastchess ]; then
  curl -sSfL -o fc.tar https://github.com/Disservin/fastchess/releases/download/v1.8.2-alpha/fastchess-linux-x86-64.tar
  mkdir -p fc && tar -xf fc.tar -C fc && install -m 755 "$(find fc -type f -name fastchess | head -1)" fastchess
fi
BOOK=UHO_Lichess_4852_v1.epd
if [ ! -f $BOOK ]; then
  curl -sSfL -o book.zip https://github.com/official-stockfish/books/raw/master/$BOOK.zip && unzip -q book.zip
fi
play() { # NAME options...
  local name=$1; shift
  mkdir -p "run-$name"; cd "run-$name"
  # fastchess prints the running result every 10 pairs; SIGINT at the time cap ends it cleanly
  timeout -s INT "${MINUTES}m" ../fastchess -engine cmd=../engine name=A "$@" -engine cmd=../engine name=B \
    -each nodes="$NODES" option.Hash=16 option.Threads=1 tc=1000+100 \
    -openings file=../$BOOK format=epd order=random -srand $((7000 + SHARD)) -rounds 5000 -games 2 -repeat \
    -concurrency 1 -draw movenumber=40 movecount=8 score=10 -resign movecount=3 score=600 \
    -ratinginterval 10 -report penta=true > "$OUT/$name-$SHARD.txt" 2>&1 || true
}
(play learned100 option.EffectMaxDepth=1 option.EffectMargin=100) &
(play static50 option.EffectMaxDepth=1 option.EffectWeightPct=0 option.EffectMargin=50) &
(play learned150 option.EffectMaxDepth=1 option.EffectMargin=150) &
(play order option.EffectOrderMul="${ORDER:-16}") &
wait
for f in "$OUT"/*.txt; do echo "$f: $(grep Ptnml "$f" | tail -1)"; grep -q Ptnml "$f"; done
