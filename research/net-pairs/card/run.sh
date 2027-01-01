#!/bin/bash
# commit-check: one 1/10-scale net on the 1080 Ti (6 to 8 h): the ceiling of all pairs of men as inputs, docs/net-pairs-2027-01-01.md; the owner's first choice for the card tonight. Alternative: the policy net, which waits.
# run.sh ARM...   ARM: a name in arms.txt. To be started through turn.sh. DRY=1 checks what needs no card. Log run.log. As ~/agent-runs/pairs-files/run.sh, whose pf-s2 is the control.
cd "${NPDIR:-$HOME/agent-runs/net-pairs}" || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024 NNUE_CUDA_REL=f,a
D=~/rustduck-data; N="nice -n 19 ionice -c 3 taskset -c 4-7"; ND=~/agent-runs/net-data; G=bin16/nnue-trainer-cuda; CTL=~/agent-runs/pairs-files/run/pf-s2
# The recipe of pf-s2, word for word
R="--epochs 4 --epoch-size 1707750000 --stream-stride 4 --loader-threads 0 --hidden 1024 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --init $HOME/agent-runs/rel-full/warm1024/net/net.bin --rel full --rel-clip 127"
# A rehearsal without a card has made-up host checks: it has a log of its own and never goes on to the arm.
LOG=run.log W=; [ -n "$REHEARSE" ] && LOG=rehearsal.log W="REHEARSAL, NOT A RESULT: " CHECKONLY=1 CHECKED=
say() { echo "$(date -u +%FT%TZ) $W$*" | tee -a $LOG; }
die() { say "FAILED: $*"; say NP_END; exit 1; }
inputs() { awk -v a="$1" '$1 == a { s = $2; $1 = $2 = ""; print "--seed " s $0; ok = 1 } END { exit !ok }' arms.txt; }
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
drop() { for n in $(seq $2 $3); do for x in "" .rel .ap; do rm -f "run/$1/net.e$n.bin$x"; done; done; }
[ $# -gt 0 ] || die "which arm? $(cut -d' ' -f1 arms.txt | tr '\n' ' ')"
for a in "$@"; do inputs $a > /dev/null || die "no arm $a"; done
sha256sum -c inputs.sha > chk/sums.out 2>&1 || die "changed since it was pinned: $(grep -v ': OK$' chk/sums.out | head -3 | tr '\n' ' ')"
while read -r f; do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' $ND/counts.txt)" ] || die "data file $f"; done < <(sed -E 's/^--data ([^ ]+).*/\1/' $ND/arms/control)
[ "$(avail)" -ge 25600 ] || die "only $(avail) MB free on /"
[ -n "$DRY" ] && { for a in "$@"; do echo "$a: $R $(inputs $a)"; done; echo DRY_OK; exit; }
[ -n "$REHEARSE" ] && exec 9> /dev/null || { exec 9<> $HOME/agent-runs/nets-gpu.lock; flock -w 1800 9; } || die "nets-gpu.lock"
for a in "$@"; do
  [ -s run/$a/done.txt ] && { say "ARM $a is already done"; continue; }
  if [ -z "$CHECKED" ]; then
    bash check.sh $(inputs $a | sed 's/.*--rel-width 512 //') > chk/check.out 2>&1 9>&-
    [ "$(tail -1 chk/check.out)" = "CHECKS OK" ] || { say "ARM $a FAILED: $(tail -1 chk/check.out)"; continue; }
    say "ARM $a checks passed: $(grep -E '^(SAME|SPEED|HOST CHECK|AGREE)' chk/check.out | tr '\n' ' ')"
  fi
  [ -n "$CHECKONLY" ] && continue
  [ "$(cat $CTL/net.bin $CTL/net.bin.rel | sha256sum | cut -c1-64)" = "$(cat $CTL/done.txt)" ] && [ "$(wc -l < $CTL/val.txt)" = 4 ] || die "the control is not the net its run wrote"
  mkdir -p run/$a; : > run/$a/val.txt; o=run/$a/net.bin; L=run/$a/train.log; t0=$SECONDS; say "ARM $a starts, $(avail) MB free"
  $N $G train $(cat $ND/arms/control) $R $(inputs $a) --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint /dev/null --out $o > $L 2>&1 9>&- &
  p=$!; seen=0; stop=
  while kill -0 $p 2>/dev/null; do
    sleep 20; e=$(grep -cE '^epoch [0-9]' $L)
    if [ $e -gt $seen ]; then seen=$e; v=$(grep -E "^epoch $e " $L | grep -oE 'val [0-9.]+' | cut -c5-); echo "$e $v" >> run/$a/val.txt
      c=$(awk -v e=$e '$1 == e { print $2 }' $CTL/val.txt); say "ARM $a epoch $e val-g13 $v (control $c)"
      drop $a 0 $((e - 1))
      # the usual stop: more than 2% above the control's
      if [ $e -lt 4 ] && awk -v v="$v" -v c="$c" 'BEGIN { exit !(v > 1.02 * c) }'; then stop=1; kill $p 2>/dev/null; fi
    fi
  done
  wait $p; rc=$?; m=$(((SECONDS - t0) / 60))
  [ -n "$stop" ] && { drop $a 0 4; say "ARM $a STOPPED after $m min: val-g13 more than 2% above the control's"; continue; }
  [ $rc = 0 ] && [ -s run/$a/net.e4.bin.ap ] || { say "ARM $a FAILED, code $rc: $(tail -1 $L | cut -c1-200)"; continue; }
  mv run/$a/net.e4.bin.ap $o.ap; drop $a 0 4
  h=$(cat $o $o.rel $o.ap | sha256sum | cut -c1-64); echo "$h" > run/$a/done.txt
  say "ARM $a DONE minutes=$m sha256=$h (net, rows and all pairs in one file)"
done
say NP_END
