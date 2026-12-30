#!/bin/bash
# commit-check: two 1/10-scale nets on the 1080 Ti, about 2.5 h each and 30 min for the warm start of h768: the same playing value for less time (docs/cheap-net-2026-12-30.md, bars there).
# run.sh ARM...   ARM: lean-s1 (--rel-lean: 23% fewer relation changes) or h768-s1 (768 columns, 512 with relations). Start through turn.sh, after ~/agent-runs/xray's control, which is the control here:
# same trainer but for the switch, data, order, seed. DRY=1 checks what needs no card. Log run.log. Made from xray/run.sh.
cd ~/agent-runs/cheap || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024 NNUE_CUDA_REL=f,a
D=~/rustduck-data; N="nice -n 19 ionice -c 3 taskset -c 4-7"; ND=~/agent-runs/net-data; G=bin16/nnue-trainer-cuda; CTL=~/agent-runs/xray/run/ctl-s1
R="--epochs 4 --epoch-size 1707750000 --stream-stride 4 --loader-threads 0 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --seed 1 --rel full --rel-width 512 --rel-clip 127"
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
die() { say "FAILED: $*"; say CHEAP_END; exit 1; }
inputs() { case $1 in lean-s1) echo "--hidden 1024 --init $HOME/agent-runs/rel-full/warm1024/net/net.bin --rel-lean";; h768-s1) echo "--hidden 768 --init $PWD/warm768/m1.bin";; *) return 1;; esac; }
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
# the nets of single epochs, once a later one or the last is written
drop() { rm -f run/"${1:?}"/net.e?.bin run/"${1:?}"/net.e?.bin.rel; }
[ $# -gt 0 ] || die "no arm named"
for a in "$@"; do inputs $a > /dev/null || die "no arm $a"; done
sha256sum -c inputs.sha > /dev/null 2>&1 || die "an input, a script or a trainer changed since it was pinned"
while read -r f; do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' $ND/counts.txt)" ] || die "data file $f"; done < <(sed -E 's/^--data ([^ ]+).*/\1/' $ND/arms/control)
# the 122 files of the warm start, in their order, by size (chain.sizes: from the pin of the first 16-wide head, 24 Dec)
case " $* " in *" h768-s1 "*) diff <(grep -v '^--data$' ~/agent-runs/rel-full/warm1024/chain.args | xargs stat -Lc '%s %n') chain.sizes > /dev/null || die "a file of the warm start is not as pinned";; esac
[ "$(avail)" -ge 25600 ] || die "only $(avail) MB free on /"
[ -n "$DRY" ] && { for a in "$@"; do echo "$a: $(inputs $a) $R"; done; [ -s $CTL/done.txt ] && echo "control done" || echo "control not done yet"; echo DRY_OK; exit; }
[ -s $CTL/done.txt ] || die "the control is not done"
exec 9<> $HOME/agent-runs/nets-gpu.lock; flock -w 1800 9 || die "nets-gpu.lock"
bash check.sh "$@" > chk/check.out 2>&1 9>&-
grep -q "^OK " chk/check.out || die "no arm passed its checks: $(grep ^FAILED chk/check.out | tail -1)"
say "checks: $(grep -E '^(OK|FAILED) ' chk/check.out | tr '\n' ';') $(grep ^SPEED chk/check.out | tr '\n' ' ')"
for a in "$@"; do
  [ -s run/$a/done.txt ] && { say "ARM $a is already done"; continue; }
  grep -qx "OK $a" chk/check.out || { say "ARM $a not trained: $(grep "^FAILED $a" chk/check.out)"; continue; }
  [ "$(avail)" -ge 25600 ] || { say "ARM $a FAILED: only $(avail) MB free on /"; continue; }
  [ $a = h768-s1 ] && { bash warm768.sh 9>&- || { say "ARM $a FAILED: warm start"; continue; }; }
  mkdir -p run/$a; : > run/$a/val.txt; o=run/$a/net.bin; L=run/$a/train.log; t0=$SECONDS; say "ARM $a starts, $(avail) MB free"
  $N $G train $(cat $ND/arms/control) $R $(inputs $a) --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint /dev/null --out $o > $L 2>&1 9>&- &
  p=$!; seen=0; stop=
  while kill -0 $p 2>/dev/null; do
    sleep 20; e=$(grep -cE '^epoch [0-9]' $L)
    if [ $e -gt $seen ]; then seen=$e; v=$(grep -E "^epoch $e " $L | grep -oE 'val [0-9.]+' | cut -c5-); echo "$e $v" >> run/$a/val.txt
      c=$(awk -v e=$e '$1 == e { print $2 }' $CTL/val.txt); say "ARM $a epoch $e val-g13 $v (control ${c:-none})"
      # more than 3% above the control's: some 60 Elo at 20 a percent, no saving of time makes that good
      if [ $e -lt 4 ] && [ -n "$c" ] && awk -v v=$v -v c=$c 'BEGIN { exit !(v > 1.03 * c) }'; then stop=1; kill $p 2>/dev/null; fi
    fi
  done
  wait $p; rc=$?; m=$(((SECONDS - t0) / 60)); drop $a
  [ -n "$stop" ] && { say "ARM $a STOPPED after $m min: val-g13 more than 3% above the control's"; continue; }
  [ $rc = 0 ] || { say "ARM $a FAILED, code $rc: $(tail -1 $L | cut -c1-200)"; continue; }
  python3 -c 'import array,sys; a=array.array("h"); a.frombytes(open(sys.argv[1],"rb").read()); print(len(a), min(a), max(a), sum(abs(x)==127 for x in a)); sys.exit(max(a)>127 or min(a)<-127)' $o.rel > run/$a/rows.txt 9>&- && say "ARM $a rows fit a byte: $(cat run/$a/rows.txt)" || { say "ARM $a FAILED: rows beyond a byte or none: $(cat run/$a/rows.txt)"; continue; }
  h=$(cat $o $o.rel | sha256sum | cut -c1-64); echo "$h" > run/$a/done.txt
  say "ARM $a DONE minutes=$m sha256=$h (net and rows in one file)"
done
say CHEAP_END
