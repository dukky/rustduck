#!/bin/bash
# Agent job: seven search switches at once, fixed-node self-play. Each shard is one row of an 8-run
# Hadamard design: engine cand has the factors with sign +, engine main the ones with sign -.
# The eighth column is a dummy (no switch): its estimate shows the noise.
set -euo pipefail
NODES=${NODES:-200000}; T=${T:-2850}; SEED=${SEED:-12230}
F=(StaleIirGap=5 BlankIirDepth=9 RootLmrDeep=1 PvRaisedDepth=4 EasyRefuteMoves=8 FalseAlarmMalusPct=100 TtCutCreditPct=100 "")
row=$((SHARD % 8)); a=(); b=(); sg=""
for c in 0 1 2 3 4 5 6 7; do
  x=$((row & c)); p=$(( ((x>>2) ^ (x>>1) ^ x) & 1 ))
  if [ $(( (p + c) % 2 )) = 0 ]; then sg+=+; [ -z "${F[$c]}" ] || a+=("option.${F[$c]}"); else sg+=-; [ -z "${F[$c]}" ] || b+=("option.${F[$c]}"); fi
done
[ -z "${DRY:-}" ] || { echo "$sg ${a[*]:-} / ${b[*]:-}"; exit 0; }
mkdir -p out e
RUSTFLAGS="-C target-cpu=native" cargo build --release --features tune
cp "${CARGO_TARGET_DIR:-target}/release/rustduck" e/rd
curl -sSL -o e/f.tar https://github.com/Disservin/fastchess/releases/download/v1.8.2-alpha/fastchess-linux-x86-64.tar
mkdir -p e/fd && tar -xf e/f.tar -C e/fd && install -m 755 "$(find e/fd -type f -name fastchess | head -1)" e/fc
curl -sSL -o e/b.zip https://github.com/official-stockfish/books/raw/master/UHO_Lichess_4852_v1.epd.zip
python3 -m zipfile -e e/b.zip e
echo "signs $sg cand ${a[*]:-} main ${b[*]:-}" | tee "out/r-$SHARD.log"
timeout -s INT "$T" e/fc -engine cmd=e/rd name=cand "${a[@]}" -engine cmd=e/rd name=main "${b[@]}" \
  -each proto=uci nodes="$NODES" tc=inf option.Hash=64 option.OwnBook=false \
  -openings file=e/UHO_Lichess_4852_v1.epd format=epd order=random -srand $((SEED + SHARD)) \
  -rounds 20000 -games 2 -repeat -concurrency "${C:-4}" -recover -ratinginterval 100 \
  -draw movenumber=34 movecount=8 score=10 -resign movecount=3 score=600 >> "out/r-$SHARD.log" 2>&1 || true
grep -E "Elo|Ptnml|Games:|illegal|disconnect" "out/r-$SHARD.log" | tail -4
grep -q Ptnml "out/r-$SHARD.log"
