#!/bin/bash
# The second half of the 24 December net again with the new data mix (docs/net-mix-second-half.md), on the desktop's GTX 1080 Ti.
# commit-check: value: tests the mix at full size without rental, about 12 h of our GPU at 150 W; alternative: a rented run from scratch, about $5. Needs the owner's word.
#   start, or go on after a stop or a reboot:  nohup setsid scripts/kb64a_second_half.sh --owner-ok > /dev/null 2>&1 < /dev/null &
#   lend the card:      touch ~/agent-runs/kb64a-mix/PAUSE    (free at the next checkpoint, 40 minutes at most: the line LENT in run.out)
#   take it back:       rm ~/agent-runs/kb64a-mix/PAUSE       (goes on by itself when card.lock is free)
set -uo pipefail
[ "${1:-}" = --owner-ok ] || { echo "needs the owner's word and mix-s1 and mix-s2 pooled at +3 or better; then: $0 --owner-ok"; exit 64; }
D=$HOME/agent-runs/kb64a-mix; Q=$(cd "$(dirname "$0")" && pwd)/kb64a_full_run.py; mkdir -p "$D/chk"; exec >> "$D/run.out" 2>&1
exec 7> "$D/this.lock"; flock -n 7 || { echo "already running"; exit 75; }
say() { echo "$(date -u +%FT%TZ) $*"; }
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib
S=$(sed 's/^/--data /' ~/agent-runs/gpu1221/mix-files.txt | tr '\n' ' ')
# The first stage's flags, for the two checks before the start.
R="$S --epochs 16 --epoch-size 2135413826 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --lr 5e-5 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 3 --init $HOME/agent-runs/kb64a-both/full/main.e32.bin --val $D/chk/val.bin --checkpoint /dev/null"
N="nice -n 19 ionice -c 3 taskset -c 4-7 env NNUE_CUDA_HEAD_CH=1024"
checks() {
  head -c 1048576 ~/rustduck-data/val-g13.bin > "$D/chk/val.bin"
  for t in kb64a-split kb64a-mix; do $N ~/agent-runs/$t/bin16/nnue-trainer-cuda train $R --shuffle-buffer 1048576 --max-batches 200 --out "$D/chk/$t.bin" > "$D/chk/$t.log" 2>&1 || { say "FAILED check run $t"; return 1; }; done
  cmp "$D/chk/kb64a-split.bin" "$D/chk/kb64a-mix.bin" || { say "FAILED: option off is not byte-identical to the 24 December trainer"; return 1; }
  say "option off: 200 GPU batches byte-identical to the trainer of 24 December"
  $N NNUE_PROGRESS_SECS=15 ~/agent-runs/kb64a-mix/bin16/nnue-trainer-cuda train $R --npm-skip 30:0.407,54:0,63:0.634 --shuffle-buffer 67108864 --max-batches 8000 --out "$D/chk/speed.bin" > "$D/chk/speed.log" 2>&1 || { say "FAILED speed run"; return 1; }
  v=$(grep -oE '[0-9.]+M pos/s \(last' "$D/chk/speed.log" | tail -1 | tr -dc 0-9.)
  say "speed $v M positions/s: about $(awk "BEGIN{printf \"%.1f\", 40573/($v*3600)}") h for both stages"
  for f in kb64a-split kb64a-mix speed; do rm -f "$D/chk/$f.bin" "$D/chk/$f.e1.bin"; done; touch "$D/chk/ok"; }
say "started, waiting for card.lock"; tries=0
while :; do
  while [ -e "$D/PAUSE" ]; do sleep 20; done
  exec 8<> ~/agent-runs/gpu-search/card.lock; flock 8
  [ -e "$D/chk/ok" ] || { flock -n ~/agent-runs/nets-gpu.lock true || flock ~/agent-runs/nets-gpu.lock true; checks || { exec 8>&-; exit 1; }; }
  [ -s "$D/pin.json" ] || { python3 "$Q" prepare --machine desktop --route second --shape both > "$D/pin.part" && mv "$D/pin.part" "$D/pin.json"; } || { say "FAILED prepare"; exec 8>&-; exit 1; }
  rc=0; python3 "$Q" run --wait --pin "$D/pin.json" --pin-sha256 "$(sha256sum "$D/pin.json" | cut -d' ' -f1)" || rc=$?
  exec 8>&-
  case $rc in
    0) say "MIX_FULL_DONE"; exit 0 ;;
    4) tries=0; say "LENT: the card is free until PAUSE is deleted" ;;
    3) say "STOPPED by a loss limit; look at second/summary.log"; exit 3 ;;
    *) tries=$((tries + 1)); say "ended with $rc, try $tries"; [ $tries -lt 3 ] || { say "GAVE UP"; exit 1; }; sleep 60 ;;
  esac
done
