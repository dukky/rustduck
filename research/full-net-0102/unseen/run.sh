#!/bin/bash
# commit-check: old against never read Leela positions in the second stage, two arms, about 3.5 h of the 1080 Ti; decides the data of h1024pp2 and of the next net's last stage
# run.sh [ARM...]   arms: old, new (both without an argument). To be started through turn.sh. DRY=1 checks what needs no card. Log run.log. docs/full-net-2027-01-02.md, section 3.
cd ~/agent-runs/unseen-0102 || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024 NNUE_CUDA_REL=f,a
here=$(cd "$(dirname "$0")" && pwd); D=~/rustduck-data; N="nice -n 19 ionice -c 3 taskset -c 4-7"; B=~/agent-runs/pawn-pairs/bin16; I=~/agent-runs/kb64a-h1024/full/main.e32.bin; C=/mnt/d/rustfish-archive/t80-2023-copy
# Main's net after its first stage; the second stage's recipe but for length and Leela's months. 5.0 billion positions after the filter.
R="--epochs 4 --epoch-size 1250000000 --stream-stride 4 --loader-threads 0 --hidden 1024 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --lr 5e-5 --lr-end 1e-6 --wdl-skip 4 --lambda 0.5 --seed 3 --half --rel full --rel-width 512 --rel-clip 127 --shuffle-buffer 67108864"
say() { echo "$(date -u +%FT%TZ) $*" | tee -a run.log; }
die() { say "FAILED: $*"; say UNSEEN_END; exit 1; }
avail() { df --output=avail -BM / | tail -1 | tr -dc 0-9; }
[ $# -gt 0 ] || set -- old new
for a in "$@"; do case $a in old|new) ;; *) die "no arm $a";; esac; done
mkdir -p run chk
sha256sum -c --quiet "$here/inputs.sha" > chk/sums.out 2>&1 || die "changed: $(head -3 chk/sums.out | tr '\n' ' ')"
# the never read months: the copy on / if it is there, else the one on D; never drive E
for f in t80-2023-11-nov.rfp t80-2023-12-dec.rfp; do
  p=data/$f; [ -s "$p" ] || p=$C/$f; [ -s "$p" ] && grep -q "$f: [0-9]* chunks\|$f: on D" copy.log || die "$f is not copied"
  [ "$(stat -Lc %s "$p")" = "$(stat -c %s "$C/$f")" ] || die "$p has another size than the copy on D"; ln -sfn "$(realpath "$p")" "$f"
done
python3 -I "$here/lists.py" "$here/../../../scripts/kb64a_sources.txt" ~/agent-runs/net-data/counts.txt copy.log > chk/lists.out || die "lists: $(tail -1 chk/lists.out)"
[ "$(avail)" -ge 26500 ] || die "only $(avail) MB free on /"
[ -n "${DRY:-}" ] && { cat chk/lists.out; wc -l old.args new.args; echo DRY_OK; exit; }
exec 9<> $HOME/agent-runs/nets-gpu.lock; flock -w 1800 9 || die "nets-gpu.lock"
for a in "$@"; do
  [ -s run/$a/done.txt ] && { say "ARM $a is already done"; continue; }
  [ "$(avail)" -ge 26500 ] || { say "ARM $a FAILED: only $(avail) MB free on /"; continue; }
  mkdir -p run/$a; o=run/$a/net.bin; L=run/$a/train.log; t0=$SECONDS; say "ARM $a starts, $(avail) MB free"
  $N $B/nnue-trainer-cuda train $(cat $a.args) $R --init $I --val $D/val-g13.bin --checkpoint /dev/null --out $o > $L 2>&1 9>&- &
  p=$!; seen=0
  while kill -0 $p 2>/dev/null; do
    sleep 20; e=$(grep -cE '^epoch [0-9]' $L)
    if [ "$e" -gt $seen ]; then seen=$e; say "ARM $a $(grep -E "^epoch $e " $L | sed 's/ mean.*//')"; rm -f run/$a/net.e$((e - 1)).bin run/$a/net.e$((e - 1)).bin.rel; fi
    [ "$(avail)" -ge 25000 ] || { kill $p; say "ARM $a: under 25 GB free on /"; }
  done
  wait $p; rc=$?; rm -f run/$a/net.e[1-4].bin run/$a/net.e[1-4].bin.rel
  [ $rc = 0 ] || { say "ARM $a FAILED, code $rc: $(tail -1 $L | cut -c1-200)"; continue; }
  grep -qE "^start val loss 0.0179[67]" $L || { say "ARM $a FAILED: start loss $(grep '^start' $L)"; continue; }
  for v in val-g13 val-g19 t80/val-t80-mar; do say "ARM $a $v $($N $B/nnue-trainer eval --net $o --val $D/$v.bin --buckets 8 --king-buckets kb64-a --threads 2 --head pairwise-skip --rel full --rel-width 512 2>/dev/null | grep -oE 'loss [0-9.]+')"; done
  python3 -I "$here/join.py" "$here/../../../scripts" $o run/$a/joined.bin || { say "ARM $a FAILED: joined.bin"; continue; }
  cat $o $o.rel | sha256sum | cut -c1-64 > run/$a/done.txt; say "ARM $a DONE minutes=$(((SECONDS - t0) / 60)) joined.bin $(sha256sum run/$a/joined.bin | cut -c1-64)"
done
say UNSEEN_END
