#!/bin/bash
# commit-check: no net comes of it: 15 minutes at most on the card: the relation trainer in the shipped shape, then the rehearsal of the full run
# Through turn.sh, on the desktop. 1: relations off = the control's trainer; the relation kernels against the host, both widths. 2: the ways of
# NNUE_CUDA_REL against each other after 400 batches, bytes and speed. 3: rel_rehearsal.sh rel512 with the fastest of those that are the same.
A=$HOME/agent-runs/rel-full; cd $A || exit 1; exec > card.out 2>&1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=$HOME/rustduck-data N="nice -n 19 taskset -c 4-7" K=$A/chk G=bin16/nnue-trainer-cuda I=$HOME/agent-runs/net-heads/run/both-m1/net.bin t0=$SECONDS
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val ../net-inputs/sm.dat --shuffle-buffer 1048576 --half --lr 2e-4 --lr-end 1e-6"
say() { echo "$(date -u +%T) $*"; }
t() { local g=$1 o=$2; shift 2; timeout 200 $N $g train $C "$@" --out $K/$o.bin > $K/$o.log 2>&1 || { say "FAILED $o: $(grep -v '^progress' $K/$o.log | tail -1 | cut -c1-250)"; return 1; }; }
rel() { echo "--head pairwise-skip --init $I --rel full --rel-width $1 --rel-clip 127"; }
drop() { rm -f $K/$1.bin $K/$1.bin.rel $K/$1.e1.bin $K/$1.e1.bin.rel; }
for g in $HOME/agent-runs/q4-merge/bin/nnue-trainer-cuda bin32/nnue-trainer-cuda; do t $g off-$(basename $(dirname $g)) --head pairwise --init $D/block2/Hm1.bin --max-batches 60; done
cmp $K/off-bin.bin $K/off-bin32.bin && say "SAME off" || say "DIFFERENT off"; drop off-bin; drop off-bin32
for w in 256 512; do NNUE_CUDA_REL=f,b2,a NNUE_CUDA_REL_CHECK=2 t $G host$w $(rel $w) --max-batches 8; grep rel-check $K/host$w.log | tail -2; drop host$w; done
best= top=0
for w in 512 256; do
  NNUE_CUDA_PROF=1 t $G ref$w $(rel $w) --max-batches 400 && { grep -oE "^prof.*wall.*" $K/ref$w.log; say "$w plain $(grep -oE '[0-9]+ pos/s ->' $K/ref$w.log)"; }
  for v in $([ $w = 512 ] && echo f b2 b4 a f,b2,a f,b4,a || echo f,b2,a f,b4,a); do
    o=v$w-${v//,/}; NNUE_CUDA_REL=$v NNUE_CUDA_PROF=1 t $G $o $(rel $w) --max-batches 400 || continue
    r=$(grep -oE '[0-9]+ pos/s ->' $K/$o.log | cut -d' ' -f1); s=DIFFERENT; cmp $K/ref$w.bin $K/$o.bin && cmp $K/ref$w.bin.rel $K/$o.bin.rel && s=SAME
    say "$w $v $s $r"; grep -oE "catchup.*wall.*" $K/$o.log; [ $s = SAME ] && [ $w = 512 ] && [ $r -gt $top ] && { top=$r; best=$v; }; drop $o
  done
done
# the replay of skipped steps with a short memory: every row is brought up to date every 8 steps
NNUE_CUDA_LAZY_CAP=16 NNUE_CUDA_REL=a t $G cap $(rel 512) --max-batches 400; cmp $K/ref512.bin.rel $K/cap.bin.rel && say "SAME cap" || say "DIFFERENT cap"
drop cap; drop ref512; drop ref256
say "BEST ${best:-plain} after $((SECONDS - t0)) s"
KB64A_REHEARSAL_SUB=8388608 KB64A_REL_KERNELS=$best timeout $((880 - SECONDS + t0)) bash src/scripts/vast_trial/rel_rehearsal.sh rel512 $A/box-card > reh-card.out 2>&1; c=$?
tail -40 reh-card.out | cut -c1-220; say "CARD_DONE rehearsal $c, $((SECONDS - t0)) s"
