#!/bin/bash
# commit-check: 1/10 net arm mix-s1 (material mix 48/36/16), ~2.2 h on the 1080 Ti, owner said yes 24 Dec; the control a-s1 exists, so one arm only
# Waits for the net matches (CARDFREE), then holds card.lock and nets-gpu.lock until training ends. Rules: docs/net-mix-1224.md on branch net-mix-bands.
cd ~/agent-runs/net-mix || exit 1
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
fail() { say "STOP: $*"; echo MIX_CARD_FREE >> run.log; exit 1; }
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; OLD=~/agent-runs/q4-merge/bin/nnue-trainer-cuda; NEW=$PWD/bin/nnue-trainer-cuda
N="nice -n 19 ionice -c 3 taskset -c 4-7"; MIX="30:0.407,54:0,63:0.634"
S=$(sed 's/^/--data /' sources.txt | tr '\n' ' ')
R="$S --epochs 4 --epoch-size 1707750000 --stream-stride 4 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 1 --init $D/block2/Hm1.bin"
sha256sum -c inputs.sha > /dev/null 2>&1 || fail "an input or trainer changed since it was pinned"
say "armed, waiting for the net matches"
until grep -q "^CARDFREE" ~/agent-runs/gpu-search/data-1224/nets3.txt 2>/dev/null; do sleep 10; done
exec 8<> ~/agent-runs/gpu-search/card.lock 9<> ~/agent-runs/nets-gpu.lock
flock -w 3600 8 || fail "card.lock not free an hour after CARDFREE"
flock -w 600 9 || fail "nets-gpu.lock not free"
while pgrep -x "mm[34]" > /dev/null; do sleep 5; done
say "card taken"
free() { df --output=avail -BG / | tail -1 | tr -dc 0-9; }
[ "$(free)" -ge 24 ] || fail "only $(free) GB free on /"
# 1. same trainer when the option is off: 200 batches, all sources, byte for byte
for t in OLD NEW; do $N ${!t} train $R --loader-threads 0 --shuffle-buffer 1048576 --max-batches 200 --val chk/val.bin --checkpoint /dev/null --out chk/gpu-$t.bin > chk/gpu-$t.log 2>&1 || fail "check run $t, see chk/gpu-$t.log"; done
cmp chk/gpu-OLD.bin chk/gpu-NEW.bin || fail "option off is not byte-identical to the control's trainer"
rm -f chk/gpu-OLD.bin chk/gpu-NEW.bin chk/gpu-OLD.e1.bin chk/gpu-NEW.e1.bin
say "option off: 200 GPU batches byte-identical to the control's trainer"
# 2. speed with the option on, real buffer; decoder threads do not change the sample stream
T=0
for t in 0 1; do
  NNUE_PROGRESS_SECS=15 $N $NEW train $R --npm-skip $MIX --loader-threads $t --threads $((2 - t)) --shuffle-buffer 67108864 --max-batches 8000 --val chk/val.bin --checkpoint /dev/null --out chk/speed.bin > chk/speed-$t.log 2>&1 || fail "speed run, see chk/speed-$t.log"
  v=$(grep -oE '[0-9.]+M pos/s \(last' chk/speed-$t.log | tail -1 | tr -dc 0-9.); T=$t
  say "speed with $t decoder threads: $v M positions/s (control 0.90)"
  awk "BEGIN{exit !($v >= 0.85)}" && break
done
rm -f chk/speed.bin chk/speed.e1.bin
# 3. the arm
mkdir -p arm; say "mix-s1 starts, $T decoder threads, $(free) GB free"
$N $NEW train $R --npm-skip $MIX --loader-threads $T --threads $((2 - T)) --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint arm/net.ckpt --out arm/net.bin > arm/train.log 2>&1; rc=$?
exec 8>&- 9>&-
echo MIX_CARD_FREE >> run.log; say "training ended, code $rc; card free"
[ $rc = 0 ] || exit 1
for v in val-g13:$D/val-g13.bin val-g19:$D/val-g19.bin val-t80-mar:$D/t80/val-t80-mar.bin; do
  $N bin/nnue-trainer eval --net arm/net.bin --val ${v#*:} --buckets 8 --king-buckets kb64-a --threads 2 --dump dump/mix-s1-${v%%:*} > dump/mix-s1-${v%%:*}.log; say "${v%%:*} $(cat dump/mix-s1-${v%%:*}.log)"; done
sha256sum arm/net.bin | tee -a run.log
say MIX_DONE
