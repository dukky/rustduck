#!/bin/bash
# commit-check: ceiling test of learned piece states, one card night approved by the owner, preparation only
# run.sh [HOURS]   the night (README.md). To be started through turn.sh by arm.sh. DRY=1 checks everything that needs no card. Log run.log, last line PIECE_END.
# Started again after an interruption it goes on: from the last checkpoint (every 30 minutes, on the overflow drive), or with what is not yet done.
# CARDTEST=1 instead: three minutes on the card, every arm at full size to its peak memory; log cardtest.log, last line CARDTEST_OK or CARDTEST_FAILED. Also through turn.sh.
cd ~/agent-runs/piece-states || exit 1
HRS=${1:-8}; S=src/research/piece-states-1231; LIB=tgt/release/libfeed.so; KEEP=/mnt/e/piece-states/keep; VD=~/rustduck-data
export PYTHONPATH=/mnt/e/piece-states/lib PYTHONDONTWRITEBYTECODE=1 OMP_NUM_THREADS=2 LD_LIBRARY_PATH=/usr/lib/wsl/lib
PY="nice -n 19 ionice -c 3 taskset -c 4-7 python3 -W ignore"
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
die() { say "FAILED: $*"; say PIECE_END; exit 1; }
avail() { df --output=avail -BM "$1" | tail -1 | tr -dc 0-9; }
sha256sum -c inputs.sha > /dev/null 2>&1 || die "a script, the feed or the judged positions changed since they were pinned"
# training data: the list and the sizes of the production control
A=~/agent-runs/net-data/arms/control; while read -r f; do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' ~/agent-runs/net-data/counts.txt)" ] || die "data file $f"; done < <(sed -E 's/^--data ([^ ]+).*/\1/' $A)
[ "$(avail /)" -ge 25600 ] || die "only $(avail /) MB free on /"
[ "$(avail /mnt/e)" -ge 25600 ] || die "only $(avail /mnt/e) MB free on E"
$PY -c 'import torch, numpy; assert torch.__version__ == "2.7.1+cu126" and "sm_60" in torch._C._cuda_getArchFlags()' || die "PyTorch does not load"
VAL="$VD/val-g13.bin $VD/val-g19.bin $VD/t80/val-t80-mar.bin"
if [ -n "$DRY" ]; then
  $PY $S/check.py $LIB tgt/release/rows $VD/val-g13.bin judged.npz > check.out 2>&1; [ "$(tail -1 check.out)" = "CHECKS OK" ] || { echo "DRY FAILED: $(tail -1 check.out)"; exit 1; }
  d=$(mktemp -d dry.XXXXXX); cp judged.npz "$d"/; r() { $PY $S/run.py "$d" --cpu --tiny --data $A --lib $LIB --keep "$d" --val $VAL --steps 40 --buffer 100000 "$@"; }
  # stopped at step 25, begun again, against the same run in one piece: the same values in the end
  r --stop-after 25 > "$d"/a.out 2>&1; [ $? = 9 ] || { echo "DRY FAILED: $(tail -1 "$d"/a.out)"; exit 1; }
  # going on, and in one arm the card is made to look full at step 10: also this must end in the same values
  PIECE_FAKE_OOM=small:10 r > "$d"/b.out 2>&1 || { echo "DRY FAILED: $(tail -1 "$d"/b.out)"; exit 1; }; grep -q "goes on from step 25" "$d"/b.out || { echo "DRY FAILED: did not go on"; exit 1; }; grep -q "small: the card is full, batches in 2 parts" "$d"/b.out || { echo "DRY FAILED: a full card was not noticed"; exit 1; }
  r --only memory > "$d"/m.out 2>&1 || { echo "DRY FAILED: $(tail -1 "$d"/m.out)"; exit 1; }
  mkdir "$d"/x; for f in "$d"/pred-*-s1.npz; do mv "$f" "$d"/x/; done; r > "$d"/c.out 2>&1 || { echo "DRY FAILED: $(tail -1 "$d"/c.out)"; exit 1; }
  $PY -c 'import sys, glob, numpy as np; F = glob.glob(sys.argv[1] + "/x/pred-*.npz"); m = max(abs(np.load(f)["v"] - np.load(f.replace("/x/", "/"))["v"]).max() for f in F); print("going on after a stop: largest difference of a value", m); sys.exit(int(len(F) != 7 or m > 1e-4))' "$d" || { echo "DRY FAILED: going on"; exit 1; }
  cp "$d"/c.out rehearsal.out; case "$d" in dry.??????) rm -r "./$d";; esac
  echo "last rehearsal: rehearsal.out; DRY_OK"; exit 0
fi
[ -e /dev/dxg ] || die "no card"
exec 9<> "$HOME"/agent-runs/nets-gpu.lock; flock -w 1800 9 || die "nets-gpu.lock"
if [ -n "$CARDTEST" ]; then
  mkdir -p memtest $KEEP; cp judged.npz memtest/; cp steps-ref.json steps-card.json || exit 1; timeout 420 $PY $S/run.py memtest --only memory --data $A --lib $LIB --keep $KEEP --val $VAL --buffer 1000000 > cardtest.log 2>&1 9>&-; c=$?
  # single steps against the CPU's (steps.json): the cold start of 1 January, the plant's and the night's schedule from a warm start
  [ $c = 0 ] && { timeout 300 $PY $S/steps.py cuda steps-card.json $(cat steps.cases) >> cardtest.log 2>&1 9>&-; c=$?; }
  [ $c = 0 ] && echo CARDTEST_OK >> cardtest.log || echo "CARDTEST_FAILED, code $c" >> cardtest.log; tail -1 cardtest.log; exit $c
fi
mkdir -p night $KEEP; cp -n judged.npz night/; say "starts, $HRS h, $(avail /) MB free on /, $(avail /mnt/e) on E"
$PY $S/run.py night --hours "$HRS" --data $A --lib $LIB --keep $KEEP --val $VAL >> run.log 2>> run.err 9>&- &
p=$!; t0=$SECONDS; why=
while kill -0 $p 2>/dev/null; do
  sleep 30
  [ "$(avail /)" -ge 25000 ] || why="under 25,000 MB free on /"
  [ $((SECONDS - t0)) -lt "$(awk -v h="$HRS" 'BEGIN { printf "%d", (h + 2) * 3600 }')" ] || why="two hours over its time"
  [ $(($(date +%s) - $(stat -c %Y run.log))) -lt 2400 ] || why="no line in the log for 40 minutes"
  [ -n "$why" ] && { say "STOPPED: $why"; kill $p; sleep 20; kill -9 $p 2>/dev/null; }
done
wait $p; rc=$?; [ $rc = 0 ] || say "run.py ended with code $rc: $(tail -1 run.err | cut -c1-300)"
$PY $S/analyse.py night > verdict.txt 2>&1; say "$(grep ^VERDICT verdict.txt || tail -1 verdict.txt)"
say PIECE_END
