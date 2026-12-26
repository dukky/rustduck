#!/bin/bash
# commit-check: five 1/10 nets that decide the next big net's data, ~2.2 h each on the 1080 Ti; owner's go 26 Dec; the control a-s1 exists
# net_data_run.sh "YYYY-MM-DD HH:MM"|now ARM...   trains the arms one after another from that UTC time. Rules: docs/net-data-1226.md.
#   LAST=1  the log then ends with NET_DATA_ALL_DONE, or NET_DATA_GAVE_UP if an arm is missing
#   DRY=1   checks everything that needs no card, prints the commands and stops
# Log: run.log. Per arm "ARM <name> DONE ..." or "ARM <name> FAILED ...". The card is free after "CARD FREE".
cd ~/agent-runs/net-data || exit 1
T0=$1; shift; ARMS="$*"; G=~/agent-runs/gpu-search; HELD=
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
[ -n "$DRY" ] && say() { echo "$*"; }
holder() { echo "$(date -u +%FT%TZ) $*" | tee -a $G/card-history.txt > $G/card-holder.txt; }
take() { # card.lock first, then nets-gpu.lock, as every net run does
  exec 8<> $G/card.lock 9<> ~/agent-runs/nets-gpu.lock
  flock -n 8 || { say "card.lock is held ($(cat $G/card-holder.txt)), waiting"; flock 8; }
  flock -w 1800 9 || { exec 8>&- 9>&-; return 1; }
  HELD=1; holder "HELD by net-data, pid $$: $ARMS"
  for i in $(seq 60); do m=$(/usr/lib/wsl/lib/nvidia-smi --query-gpu=memory.used --format=csv,noheader,nounits); [ "$m" -lt 2500 ] && break; sleep 5; done
  w=$(/usr/lib/wsl/lib/nvidia-smi --query-gpu=power.limit --format=csv,noheader,nounits)
  [ "${w%.*}" = 150 ] || { say "the card's limit is $w W, not 150"; release; return 1; }
  say "card taken, $m MB of its memory in use"; }
release() { [ -n "$HELD" ] || return 0; holder "FREE (last: net-data)"; exec 8>&- 9>&-; HELD=; say "CARD FREE"; }
DONE=; MISSING=
finish() { release; [ -n "$DRY" ] && return
  for a in $ARMS; do [ -s run/$a/done.txt ] || MISSING="$MISSING $a"; done
  if [ -n "$MISSING" ]; then say "NET_DATA_GAVE_UP missing:$MISSING"; elif [ -n "$LAST" ]; then say NET_DATA_ALL_DONE; else say "BATCH DONE: $ARMS"; fi; }
fail() { say "STOP: $*"; exit 1; }
if [ -z "$DRY" ]; then exec 7> run.lock; flock -n 7 || { echo "net_data_run.sh is already running"; exit 1; }; trap finish EXIT; trap 'exit 1' TERM INT; fi
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; OLD=~/agent-runs/q4-merge/bin/nnue-trainer-cuda; NEW=$PWD/bin/nnue-trainer-cuda
N="nice -n 19 ionice -c 3 taskset -c 4-7"
# The control's command (net-night/a-s1); only the --data list differs
R="--epochs 4 --epoch-size 1707750000 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 1 --init $D/block2/Hm1.bin"
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
files() { sed -E 's/^--data ([^ ]+).*/\1/' arms/$1; }
source_ok() { # every file as large as when it was pinned, and readable
  local f; for f in $(files $1); do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' counts.txt)" ] && head -c 65536 "$f" > /dev/null || { echo "$f"; return 1; }; done
  ! files $1 | grep -E 'val|mar|ls910|/D210[23]'; }
sha256sum -c inputs.sha > /dev/null 2>&1 || fail "an input, a data list or a trainer changed since it was pinned"
for a in $ARMS; do [ -s arms/$a ] || fail "no arm $a"; [ -s run/$a/done.txt ] || b=$(source_ok $a) || say "WARNING, arm $a: bad source $b"; done
[ "$(avail)" -ge 25000 ] || fail "only $(avail) MB free on /"
if [ -n "$DRY" ]; then for a in $ARMS; do echo "$a: $(wc -l < arms/$a) files; $NEW train <arms/$a> $R --shuffle-buffer 67108864"; done; echo DRY_OK; exit; fi
say "armed for $T0 UTC: $ARMS"
[ "$T0" = now ] || while [ $(date +%s) -lt $(date -u -d "$T0" +%s) ]; do sleep 5; done
take || fail "nets-gpu.lock or the card's power limit"
# With weights off the new trainer must still be the control's: 200 GPU batches of all 116 sources, byte for byte
if [ ! -s chk/same.ok ]; then
  for t in OLD NEW; do $N ${!t} train $(cat arms/control) $R --shuffle-buffer 1048576 --max-batches 200 --val chk/val.bin --checkpoint /dev/null --out chk/g-$t.bin > chk/g-$t.log 2>&1 || fail "check run $t, see chk/g-$t.log"; done
  cmp chk/g-OLD.bin chk/g-NEW.bin || fail "weights off is not byte-identical to the control's trainer"
  rm -f chk/g-*.bin chk/g-*.progress; date -u > chk/same.ok; say "weights off: 200 GPU batches byte-identical to the control's trainer"
fi
evaluate() { # losses on two CPU threads, after the card is free
  local a=$1 v l=; for v in val-g13:$D/val-g13.bin val-g19:$D/val-g19.bin val-t80-mar:$D/t80/val-t80-mar.bin; do
    $N bin/nd-eval eval --net run/$a/net.bin --val ${v#*:} --buckets 8 --king-buckets kb64-a --threads 2 --dump dump/$a-${v%%:*} > dump/$a-${v%%:*}.log 2>&1 || return 1
    l="$l ${v%%:*}=$(grep -oE 'loss [0-9.]+' dump/$a-${v%%:*}.log | tail -1 | cut -c6-)"; done
  echo "$l"; }
first=1
for a in $ARMS; do
  [ -s run/$a/done.txt ] && { say "ARM $a is already done"; continue; }
  if [ -z "$first" ]; then # the gap: anybody who wants the card has 90 s to take it, then we queue behind them
    say "gap before $a: card free for others, 25 minutes at most by agreement"; release
    for i in $(seq 18); do sleep 5; flock -n $G/card.lock true || break; done
    take || { say "ARM $a FAILED: nets-gpu.lock or power limit"; continue; }
  fi; first=
  b=$(source_ok $a) || { say "ARM $a FAILED: source $b"; continue; }
  [ "$(avail)" -ge 24000 ] || { say "ARM $a FAILED: only $(avail) MB free on /"; continue; }
  mkdir -p run/$a; rc=1
  for try in 1 2; do
    t0=$SECONDS; say "ARM $a starts, try $try, $(avail) MB free on /"
    $N $NEW train $(cat arms/$a) $R --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint run/$a/net.ckpt --out run/$a/net.bin > run/$a/train$try.log 2>&1 7>&- 8>&- 9>&-; rc=$?
    [ $rc = 0 ] && break
    say "training $a failed, code $rc: $(tail -1 run/$a/train$try.log | cut -c1-200)"
    [ $((SECONDS - t0)) -lt 2400 ] || break   # only an early failure is worth a second start from the beginning
  done
  [ $rc = 0 ] || { say "ARM $a FAILED, code $rc"; rm -f run/$a/net.e?.bin; continue; }
  mins=$(((SECONDS - t0) / 60)); rm -f run/$a/net.e?.bin run/$a/net.ckpt
  release; h=$(sha256sum < run/$a/net.bin | cut -c1-64); say "ARM $a TRAINED in $mins min, sha256 $h"
  # Engine check, bench and losses run while the card is free; the next arm starts only when the losses are in.
  nohup setsid $N bash net_data_engine.sh $a > run/$a/engine.log 2>&1 < /dev/null 7>&- 8>&- 9>&- &
  l=$(evaluate $a) || l=" losses FAILED, see dump/"
  echo "$h$l" > run/$a/done.txt; say "ARM $a DONE$l minutes=$mins sha256=$h net=$PWD/run/$a/net.bin"
done
