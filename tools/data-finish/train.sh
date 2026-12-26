#!/bin/bash
# commit-check: small nets for the question "hard 5,000 nodes or finish the depth?"; up to 3.5 h on the 1080 Ti, only after the coordinator's GO.
# train.sh pilot   passes (2, 4 or 8) chosen on the HARD data alone, before any net sees the finishing data
# train.sh arms    hard and finish, seeds 1-4, the chosen passes; then widened to kb64-a without training, for the games
# Needs lists hard.txt and finish.txt (one packed file a line) and count.txt (positions in each side, equal). Waits for the file GO_<step>.
# One king bucket (m1), 1.2M input weights, from random weights: nothing it knows comes from other data, and 250M positions are not learnt by heart.
set -u
cd "${DIR:-$HOME/agent-runs/data-finish}" || exit 1
D=${VALDIR:-$HOME/rustduck-data} B=${BIN:-$HOME/agent-runs/q4-merge/bin}; G=${TRAINER:-$B/nnue-trainer-cuda} C=$B/nnue-trainer
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
N="nice -n 19 taskset -c ${CPUS:-4-7}"; POS=$(cat count.txt); BUF=${BUF:-67108864}
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
fail() { say "STOP: $*"; exit 1; }
trap 'exec 8>&- 9>&-; say FINISH_CARD_FREE' EXIT
arm() { # name list passes seed
  local a=() f; [ -s "$1.done" ] && return 0
  while read -r f; do a+=(--data "$f"); done < "$2.txt"
  [ "$(df --output=avail -BG / | tail -1 | tr -dc 0-9)" -ge 24 ] || fail "less than 24 GB free"
  $N $G train "${a[@]}" --shuffle-buffer $BUF --stream-stride 4 --loader-threads 0 --epochs 1 --epoch-size $((POS * $3)) \
    --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --half --king-buckets m1 --lr 1e-3 --lr-end 1e-6 \
    --wdl-skip 4 --lambda 0.5 --seed "$4" --val $D/val-g13.bin --checkpoint /dev/null --out "$1.bin" > "$1.log" 2>&1 || fail "$1: $(tail -1 "$1.log" | cut -c1-200)"
  local v r=""; for v in val-g13.bin val-g19.bin t80/val-t80-mar.bin; do
    r+=" $(basename $v .bin) $($N $C eval --net "$1.bin" --val $D/$v --buckets 8 --king-buckets m1 --threads 2 | grep -oE 'loss [0-9.]+' | cut -c6-)"; done
  rm -f "$1".e[0-9]*.bin; echo "$r" > "$1.done"; say "ARM $1 DONE$r $(sha256sum "$1.bin" | cut -c1-16)"
}
widen() { # the same net in the shape the engine reads: a step of size 0, then a check that the loss is the same
  $N $C train --data widen.dat --val widen.dat --hidden 1536 --buckets 8 --threads 2 --head pairwise --king-buckets kb64-a --factorise --init "$1.bin" \
    --epochs 1 --epoch-size 16384 --max-batches 1 --lr 0 --lr-end 0 --checkpoint /dev/null --out "$1.kb64a.bin" > "$1.widen.log" 2>&1 || fail "widen $1"
  local x y; x=$($C eval --net "$1.bin" --val widen.dat --buckets 8 --king-buckets m1 --threads 2 | grep -oE 'loss [0-9.]+')
  y=$($C eval --net "$1.kb64a.bin" --val widen.dat --buckets 8 --king-buckets kb64-a --threads 2 | grep -oE 'loss [0-9.]+')
  rm -f "$1".kb64a.e[0-9]*.bin; [ -n "$x" ] && [ "$x" = "$y" ] || fail "widened $1 differs: $x, $y"; say "NET $1.kb64a.bin same loss as $1.bin"
}
step=${1:?pilot or arms}; say "$step armed, $POS positions a side"
until [ -e "GO_$step" ]; do sleep 10; done
L1=${LOCK1:-$HOME/agent-runs/gpu-search/card.lock} L2=${LOCK2:-$HOME/agent-runs/nets-gpu.lock}; exec 8<> "$L1" 9<> "$L2"
flock 8; flock 9; say "card taken"
head -c 640000 ~/rustduck-data/val-g10.bin > widen.dat
if [ "$step" = pilot ]; then
  for p in 2 4 8; do arm pilot-p$p hard $p 1; done
  best=$(for p in 2 4 8; do echo "$(awk '{print $NF}' pilot-p$p.done) $p"; done | sort -n | head -1 | cut -d' ' -f2)
  echo "$best" > passes.txt; say "PILOT DONE: $best passes (lowest loss on T80 March, which neither program made)"
else
  p=$(cat passes.txt) || fail "no pilot yet"
  for s in ${SEEDS:-1 2 3 4}; do for x in hard finish; do arm $x-s$s $x "$p" $s; widen $x-s$s; done; done
  say "ARMS DONE"
fi
