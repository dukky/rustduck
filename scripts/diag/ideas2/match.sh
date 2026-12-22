#!/bin/bash
# Fixed-node self-play of one switch against the same binary with it off (agent job; one arm per shard).
set -euo pipefail
# name,Opt=val,Opt=val. near1 is the control: trusting every bound one ply too shallow is just a reduction.
ARMS=(near100,NearCutPlies=4,NearCutMargin=100 child8,ChildTtCutMinDepth=8 near1,NearCutPlies=1,NearCutMargin=0)
NODES=${NODES:-100000}; C=${C:-4}; T=${T:-2400}; ROUNDS=${ROUNDS:-2000}
A=${ARMS[$((SHARD % ${#ARMS[@]}))]}; name=${A%%,*}
mkdir -p out e
RUSTFLAGS="-C target-cpu=native" cargo build --release --features tune
cp "${CARGO_TARGET_DIR:-target}/release/rustduck" e/rd
curl -sSL -o e/f.tar https://github.com/Disservin/fastchess/releases/download/v1.8.2-alpha/fastchess-linux-x86-64.tar
mkdir -p e/fd && tar -xf e/f.tar -C e/fd && install -m 755 "$(find e/fd -type f -name fastchess | head -1)" e/fc
curl -sSL -o e/b.zip https://github.com/official-stockfish/books/raw/master/UHO_Lichess_4852_v1.epd.zip
python3 -m zipfile -e e/b.zip e
opts=(); IFS=, read -ra kv <<< "${A#*,}"; for x in "${kv[@]}"; do opts+=("option.$x"); done
timeout -s INT "$T" e/fc -engine cmd=e/rd name=cand "${opts[@]}" -engine cmd=e/rd name=main \
  -each proto=uci nodes="$NODES" tc=inf option.Hash=64 option.OwnBook=false \
  -openings file=e/UHO_Lichess_4852_v1.epd format=epd order=random -srand $((7100 + SHARD)) \
  -rounds "$ROUNDS" -games 2 -repeat -concurrency "$C" -recover -ratinginterval ${RI:-10} \
  -draw movenumber=34 movecount=8 score=10 -resign movecount=3 score=600 > "out/$name-$SHARD.log" 2>&1 || true
grep -E "Elo|Ptnml|Games:|loses on|illegal|disconnect" "out/$name-$SHARD.log" | tail -6 | sed "s/^/$name /"
grep -q Ptnml "out/$name-$SHARD.log"
