#!/bin/bash
# commit-check: 1/10 net arm mix-s2 (material mix 48/36/16, seed 2), ~2.2 h on the 1080 Ti, by the rule after +6.4 [+0.3, +12.5] for seed 1; the control a-s2 exists
# Starts on GO_S2 (written when the SPSA tune ends) or 3 minutes after the tune's process has gone. Holds card.lock and nets-gpu.lock until training ends,
# then writes MIX2_CARD_FREE, also after an error. Rules: docs/net-mix-1224.md on branch net-mix-bands.
cd ~/agent-runs/net-mix || exit 1
TUNE=${1:?PID of the tune}; echo $$ > run-s2.pid
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run-s2.log; }
FREED=; free_card() { [ -n "$FREED" ] && return; exec 8>&- 9>&-; echo MIX2_CARD_FREE >> run-s2.log; FREED=1; }
trap free_card EXIT
fail() { say "STOP: $*"; exit 1; }
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; OLD=~/agent-runs/q4-merge/bin/nnue-trainer-cuda; NEW=$PWD/bin/nnue-trainer-cuda
N="nice -n 19 ionice -c 3 taskset -c 4-7"; MIX="30:0.407,54:0,63:0.634"
S=$(sed 's/^/--data /' sources.txt | tr '\n' ' ')
R="$S --epochs 4 --epoch-size 1707750000 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 2 --init $D/block2/Hm1.bin"
sha256sum -c inputs.sha > /dev/null 2>&1 || fail "an input or trainer changed since it was pinned"
tune_alive() { [ "$(ps -o args= -p $TUNE 2>/dev/null)" = "bash tune.sh" ]; }
tune_alive && say "armed, tune $TUNE is running" || say "armed, but no tune with PID $TUNE"
gone=0
until [ -e GO_S2 ]; do
  if tune_alive; then gone=0; else gone=$((gone + 1)); [ $gone -ge 18 ] && { say "the tune has gone without GO_S2: starting"; break; }; fi
  sleep 10
done
exec 8<> ~/agent-runs/gpu-search/card.lock 9<> ~/agent-runs/nets-gpu.lock
flock -n 8 || { say "card.lock is held by someone else, waiting for it"; flock 8; }
flock -w 1800 9 || fail "nets-gpu.lock not free"
for i in $(seq 60); do m=$(/usr/lib/wsl/lib/nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits); [ "$m" -lt 2500 ] && break; sleep 5; done
say "card taken, $m MB of its memory in use"
avail() { df --output=avail -BG / | tail -1 | tr -dc 0-9; }
[ "$(avail)" -ge 24 ] || fail "only $(avail) GB free on /"
for t in OLD NEW; do $N ${!t} train $R --shuffle-buffer 1048576 --max-batches 200 --val chk/val.bin --checkpoint /dev/null --out chk/s2-$t.bin > chk/s2-$t.log 2>&1 || fail "check run $t, see chk/s2-$t.log"; done
cmp chk/s2-OLD.bin chk/s2-NEW.bin || fail "option off is not byte-identical to the control's trainer"
rm -f chk/s2-OLD.bin chk/s2-NEW.bin chk/s2-OLD.e1.bin chk/s2-NEW.e1.bin
say "option off, seed 2: 200 GPU batches byte-identical to the control's trainer"
mkdir -p arm2; rc=1
for try in 1 2; do
  t0=$SECONDS; say "mix-s2 starts, try $try, $(avail) GB free"
  $N $NEW train $R --npm-skip $MIX --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint arm2/net.ckpt --out arm2/net.bin > arm2/train$try.log 2>&1; rc=$?
  [ $rc = 0 ] && break
  say "training failed, code $rc: $(tail -1 arm2/train$try.log | cut -c1-200)"
  [ $((SECONDS - t0)) -lt 2400 ] || break   # only an early failure is worth a second start from the beginning
done
free_card; say "training ended, code $rc; card free"
[ $rc = 0 ] || fail "no net"
for v in val-g13:$D/val-g13.bin val-g19:$D/val-g19.bin val-t80-mar:$D/t80/val-t80-mar.bin; do
  $N bin/nnue-trainer eval --net arm2/net.bin --val ${v#*:} --buckets 8 --king-buckets kb64-a --threads 2 --dump dump/mix-s2-${v%%:*} > dump/mix-s2-${v%%:*}.log; say "$(cat dump/mix-s2-${v%%:*}.log)"; done
sha256sum arm2/net.bin | tee -a run-s2.log
say MIX2_DONE
