#!/bin/bash
# commit-check: net-input arms at 1/10 scale on the 1080 Ti, "wide" about 2.3 h, relations 4-5 h; coordinator's go 26 Dec 20:03; rules in docs/net-inputs-1226.md
# run.sh ARM...   (wide, rel512, kinds512)  to be started through turn.sh, which holds card.lock; takes nets-gpu.lock itself, as every net run does.
# The control's command (a-s1: same data, order, seed, schedule); an arm only adds its inputs, whose rows start at zero.
# Stops an arm whose val-g13 loss at an epoch end is more than 2% above a-s1's at the same point. DRY=1 checks everything that needs no card.
# Log run.log: per arm "ARM <name> DONE ...", "STOPPED ..." or "FAILED ..."; after the last one NET_INPUTS_END.
cd ~/agent-runs/net-inputs || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; N="nice -n 19 ionice -c 3 taskset -c 4-7"; ND=~/agent-runs/net-data
R="--epochs ${EPOCHS:-4} --epoch-size ${ESIZE:-1707750000} --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 1 --init $D/block2/Hm1.bin"
CTL=(0 0.019247 0.018900 0.018683 0.018599)   # a-s1, val-g13 after each epoch
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
die() { say "FAILED: $*"; say NET_INPUTS_END; exit 1; }
inputs() { case $1 in wide) echo "--wide";; rel512) echo "--rel full --rel-width 512";; kinds512) echo "--rel kinds --rel-width 512";; *) return 1;; esac; }
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
for a in "$@"; do inputs $a > /dev/null || die "no arm $a"; done
sha256sum -c inputs.sha > /dev/null 2>&1 || die "an input, the data list or a trainer changed since it was pinned"
while read -r f; do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' $ND/counts.txt)" ] || die "data file $f"; done < <(sed -E 's/^--data ([^ ]+).*/\1/' $ND/arms/control)
[ "$(avail)" -ge 25600 ] || die "only $(avail) MB free on /"
[ -n "$DRY" ] && { for a in "$@"; do echo "$a: $(inputs $a) $R"; done; echo DRY_OK; exit; }
G=$PWD/bin/nnue-trainer-cuda OLD=$HOME/agent-runs/q4-merge/bin/nnue-trainer-cuda K=60 LOCK=$HOME/agent-runs/nets-gpu.lock
[ -n "$TEST" ] && G=$PWD/bin/nnue-trainer OLD=$HOME/agent-runs/q4-merge/bin/nnue-trainer K=3 LOCK=$PWD/test.lock   # rehearsal on the CPU
exec 9<> $LOCK; flock -w 1800 9 || die "nets-gpu.lock"
w=$(/usr/lib/wsl/lib/nvidia-smi --query-gpu=power.limit --format=csv,noheader,nounits); [ "${w%.*}" = 150 ] || say "note: the card's limit is $w W, not 150"
# Two checks on the card before anything long: inputs off = the control's trainer byte for byte; the relation kernels against the host.
C="--data $D/ci9/s95.rfp $R --shuffle-buffer 1048576 --val sm.dat --checkpoint /dev/null"
for t in $OLD $G; do $N $t train $C --max-batches $K --out chk/o-$(basename $(dirname $(dirname $t))).bin > chk/o.log 2>&1 9>&- || die "check run $t: $(tail -1 chk/o.log | cut -c1-200)"; done
cmp chk/o-q4-merge.bin chk/o-net-inputs.bin || die "inputs off is not byte-identical to the control's trainer"
NNUE_CUDA_REL_CHECK=2 $N $G train $C --max-batches 6 $(inputs rel512) --out chk/oc.bin > chk/rel.log 2>&1 9>&-
awk '/rel-check/ { n++; for (i = 1; i < NF; i++) if ($i == "diff") { if ($(i+1) > 1e-4 * ($(i+3) + 0)) bad = 1 } } END { exit !(n >= 4 && !bad) }' chk/rel.log && say "checks passed: off byte-identical; $(grep -c rel-check chk/rel.log) relation checks" || { say "relation check NOT passed: $(grep -E 'rel-check|panicked' chk/rel.log | tail -1)"; RELBAD=1; }
rm -f chk/o*
[ -n "$TEST" ] && RELBAD= CTL=(0 1 1 1 1)
for a in "$@"; do
  [ $a != wide ] && [ -n "$RELBAD" ] && { say "ARM $a FAILED: its kernels did not pass"; continue; }
  [ -s run/$a/done.txt ] && { say "ARM $a is already done"; continue; }
  [ "$(avail)" -ge 25600 ] || { say "ARM $a FAILED: only $(avail) MB free on /"; continue; }
  mkdir -p run/$a; o=run/$a/net.bin; L=run/$a/train.log; t0=$SECONDS; say "ARM $a starts, $(avail) MB free"
  $N $G train $(cat $ND/arms/control) $R $(inputs $a) --shuffle-buffer ${BUF:-67108864} ${MORE:-} --val $D/val-g13.bin --checkpoint /dev/null --out $o > $L 2>&1 9>&- &
  p=$!; seen=0; stop=
  while kill -0 $p 2>/dev/null; do
    sleep 20; e=$(grep -cE '^epoch [0-9]' $L)
    if [ $e -gt $seen ]; then seen=$e; v=$(grep -E "^epoch $e " $L | grep -oE 'val [0-9.]+' | cut -c5-); say "ARM $a epoch $e val-g13 $v (a-s1 ${CTL[$e]})"
      # the epoch's files are not needed: 230 MB each
      rm -f run/$a/net.e$((e-1)).bin run/$a/net.e$((e-1)).bin.rel run/$a/net.e$((e-1)).bin.thr
      if [ $e -lt 4 ] && awk -v v=$v -v c=${CTL[$e]} 'BEGIN { exit !(v > 1.02 * c) }'; then stop=1; kill $p 2>/dev/null; fi
    fi
  done
  wait $p; rc=$?; m=$(((SECONDS - t0) / 60)); rm -f run/$a/net.e?.bin run/$a/net.e?.bin.rel run/$a/net.e?.bin.thr
  [ -n "$stop" ] && { say "ARM $a STOPPED after $m min: val-g13 more than 2% above a-s1's"; continue; }
  [ $rc = 0 ] || { say "ARM $a FAILED, code $rc: $(tail -1 $L | cut -c1-200)"; continue; }
  say "ARM $a TRAINED in $m min"
  x=$o.rel; [ -s $x ] || x=$o.thr
  h=$(cat $o $x | sha256sum | cut -c1-64); echo "$h" > run/$a/done.txt
  say "ARM $a DONE minutes=$m sha256=$h (net and rows in one file)"
  # losses and the engine check on two CPU threads, beside the next arm
  (exec 9>&-; nohup setsid $N bash after.sh $a "$(inputs $a)" > run/$a/after.log 2>&1 < /dev/null &)
done
say NET_INPUTS_END
