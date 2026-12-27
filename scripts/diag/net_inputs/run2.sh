#!/bin/bash
# commit-check: relation arms with clipped rows at 1/10 scale on the 1080 Ti, 256 columns 2.6 to 2.8 h, 512 about 3 to 3.5 h; coordinator's go 27 Dec; rules in docs/net-inputs-1226.md
# run2.sh ARM...   (rel256c, rel512c: run.sh's arms with --rel-clip 127, trainers of ~/agent-runs/net-clip)  to be started through turn.sh, which holds card.lock; takes nets-gpu.lock itself, as every net run does.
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
inputs() { case $1 in rel256c) echo "--rel full --rel-width 256";; rel512c) echo "--rel full --rel-width 512";; *) return 1;; esac; }
CLIP="--rel-clip 127" B2=$HOME/agent-runs/net-clip/bin
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
for a in "$@"; do inputs $a > /dev/null || die "no arm $a"; done
sha256sum -c inputs.sha > /dev/null 2>&1 && sha256sum -c inputs2.sha > /dev/null 2>&1 || die "an input, the data list or a trainer changed since it was pinned"
while read -r f; do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' $ND/counts.txt)" ] || die "data file $f"; done < <(sed -E 's/^--data ([^ ]+).*/\1/' $ND/arms/control)
[ "$(avail)" -ge 25600 ] || die "only $(avail) MB free on /"
[ -n "$DRY" ] && { for a in "$@"; do echo "$a: $(inputs $a) $CLIP $R"; done; echo DRY_OK; exit; }
LOCK=$HOME/agent-runs/nets-gpu.lock
exec 9<> $LOCK; flock -w 1800 9 || die "nets-gpu.lock"
w=$(/usr/lib/wsl/lib/nvidia-smi --query-gpu=power.limit --format=csv,noheader,nounits); [ "${w%.*}" = 150 ] || say "note: the card's limit is $w W, not 150"
# Checks on the card before anything long, about 4 minutes; the faster trainer first, the plain one (only --rel-clip added) if it fails.
[ -n "$SKIP_CHECKS" ] || bash check2.sh > chk/check2.out 2>&1 9>&-
G=$(sed -n 's/^USE //p' chk/check2.out | tail -1); [ -x "$G" ] || die "no trainer passed: $(grep -E 'DIFFERENT|BAD|FAILED' chk/check2.out | tail -1 | cut -c1-200)"
say "checks passed: trainer $(basename $G); $(grep -E '^SPEED' chk/check2.out | tr '\n' ' ')"
for a in "$@"; do
  [ -s run/$a/done.txt ] && { say "ARM $a is already done"; continue; }
  [ "$(avail)" -ge 25600 ] || { say "ARM $a FAILED: only $(avail) MB free on /"; continue; }
  mkdir -p run/$a; o=run/$a/net.bin; L=run/$a/train.log; t0=$SECONDS; say "ARM $a starts, $(avail) MB free"
  $N $G train $(cat $ND/arms/control) $R $(inputs $a) $CLIP --shuffle-buffer ${BUF:-67108864} ${MORE:-} --val $D/val-g13.bin --checkpoint /dev/null --out $o > $L 2>&1 9>&- &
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
  python3 -c 'import array,sys; a=array.array("h"); a.frombytes(open(sys.argv[1],"rb").read()); print(len(a), min(a), max(a), sum(abs(x)==127 for x in a)); sys.exit(max(a)>127 or min(a)<-127)' $o.rel > run/$a/rows.txt 9>&- && say "ARM $a rows fit a byte: $(cat run/$a/rows.txt) (values, least, greatest, at the limit)" || say "ARM $a WARNING: rows beyond a byte: $(cat run/$a/rows.txt)"
  x=$o.rel; [ -s $x ] || x=$o.thr
  h=$(cat $o $x | sha256sum | cut -c1-64); echo "$h" > run/$a/done.txt
  say "ARM $a DONE minutes=$m sha256=$h (net and rows in one file)"
  # losses and the engine check on two CPU threads, beside the next arm
  (exec 9>&-; nohup setsid $N bash after.sh $a "$(inputs $a)" > run/$a/after.log 2>&1 < /dev/null &)
done
say NET_INPUTS_END
