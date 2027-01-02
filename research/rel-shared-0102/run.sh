#!/bin/bash
# commit-check: one 1/10-scale net on the 1080 Ti (about 3 h, control done): do shared rows for the attack relations, which cost the engine nothing, keep their gain at 1,024 columns?
# docs/rel-shared-cuda-2027-01-02.md; the alternative is leaving them out of the next full net or putting them in untested.
# run.sh relsh-s2     To be started through turn.sh. DRY=1 checks what needs no card. Log run.log. After ~/agent-runs/pawn-pairs/run-s2.sh, whose pairs-s2 is the control.
cd ~/agent-runs/rel-shared || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024 NNUE_CUDA_REL=f,a
unset NNUE_CUDA_REL_CHECK NNUE_CKPT_RELOAD NNUE_CUDA_LAZY_CAP
D=~/rustduck-data; N="nice -n 19 ionice -c 3 taskset -c 4-7"; ND=~/agent-runs/net-data; G=bin/nnue-trainer-cuda; CTL=~/agent-runs/pawn-pairs/run/pairs-s2
R="--epochs 4 --epoch-size 1707750000 --stream-stride 4 --loader-threads 0 --hidden 1024 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --lr 2e-4 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --half --init $HOME/agent-runs/rel-full/warm1024/net/net.bin --rel full --rel-clip 127"
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
die() { say "FAILED: $*"; say ARM_END; exit 1; }
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
a=${1:-none}; I=$(awk -v a="$a" '$1 == a { s = $2; $1 = $2 = ""; print "--seed " s $0 }' arms.txt); [ -n "$I" ] || die "no arm $a"
sha256sum -c inputs.sha > chk/sums.out 2>&1 || die "changed since it was pinned: $(grep -v ': OK$' chk/sums.out | head -3 | tr '\n' ' ')"
while read -r f; do [ "$(stat -Lc %s "$f" 2>/dev/null)" = "$(awk -v f="$f" '$4 == f { print $3 }' $ND/counts.txt)" ] || die "data file $f"; done < <(sed -E 's/^--data ([^ ]+).*/\1/' $ND/arms/control)
[ "$(cat $CTL/net.bin $CTL/net.bin.rel | sha256sum | cut -c1-64)" = "$(cat $CTL/done.txt)" ] && [ "$(wc -l < $CTL/val.txt)" = 4 ] || die "the control is not the net its run wrote"
[ "$(avail)" -ge 25600 ] || die "only $(avail) MB free on /"
[ -n "${DRY:-}" ] && { echo "$a: $R $I"; echo DRY_OK; exit; }
[ -s run/$a/done.txt ] && { say "ARM $a is already done"; exit; }
exec 9<> $HOME/agent-runs/nets-gpu.lock; flock -w 1800 9 || die "nets-gpu.lock"
# The card's part once more with the pinned program, half a minute.
bash check.sh off > chk/before.out 2>&1 9>&-; [[ "$(tail -1 chk/before.out)" == "off OK"* ]] || die "check.sh off: $(tail -1 chk/before.out)"
mkdir -p run/$a; : > run/$a/val.txt; o=run/$a/net.bin; L=run/$a/train.log; t0=$SECONDS; say "ARM $a starts, $(avail) MB free"
drop() { for n in $(seq $1 $2); do rm -f "run/$a/net.e$n.bin" "run/$a/net.e$n.bin.rel"; done; }
$N $G train $(cat $ND/arms/control) $R $I --shuffle-buffer 67108864 --val $D/val-g13.bin --checkpoint /dev/null --out $o > $L 2>&1 9>&- &
p=$!; seen=0; stop=
while kill -0 $p 2>/dev/null; do
  sleep 20; e=$(grep -cE '^epoch [0-9]' $L)
  if [ $e -gt $seen ]; then seen=$e; v=$(grep -E "^epoch $e " $L | grep -oE 'val [0-9.]+' | cut -c5-); echo "$e $v" >> run/$a/val.txt
    c=$(awk -v e=$e '$1 == e { print $2 }' $CTL/val.txt); say "ARM $a epoch $e val-g13 $v (control $c)"; drop 0 $((e - 1))
    # the usual stop: more than 2% above the control's
    if [ $e -lt 4 ] && awk -v v="$v" -v c="$c" 'BEGIN { exit !(v > 1.02 * c) }'; then stop=1; kill $p 2>/dev/null; fi
  fi
done
wait $p; rc=$?; drop 0 4
[ -n "$stop" ] && die "ARM $a stopped: val-g13 more than 2% above the control's"
[ $rc = 0 ] || die "ARM $a, code $rc: $(tail -1 $L | cut -c1-200)"
python3 -I -c 'import array,sys; a=array.array("h"); a.frombytes(open(sys.argv[1],"rb").read()); print(len(a), min(a), max(a), sum(abs(x)==127 for x in a)); sys.exit(len(a)!=75946*512 or max(a)>127 or min(a)<-127)' $o.rel > run/$a/rows.txt 9>&- || die "rows beyond a byte or none: $(cat run/$a/rows.txt)"
h=$(cat $o $o.rel | sha256sum | cut -c1-64); echo "$h" > run/$a/done.txt
say "ARM $a DONE minutes=$(((SECONDS - t0) / 60)) sha256=$h (net and rows in one file), rows fit a byte: $(cat run/$a/rows.txt). Next: judge.sh $a"
say ARM_END
