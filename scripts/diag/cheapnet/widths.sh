#!/bin/bash
# commit-check: no training: 9 batches a width on the CPU, then on the card (under 3 minutes): do the two trainers agree at every width?
# widths.sh cpu      the host's half, no card
# widths.sh card     the card's half, inside a turn: turn.sh NAME now bash widths.sh card. Then compares; the last line is WIDTHS_OK or WIDTHS_FAILED.
# Per case: 8 batches from a random start (losses), then 1 batch from that net on both sides, whose first Adam moments are the gradient of each layer (ckptcmp.py).
# Cases: 512, 768, 1,024, 1,536 columns; 1,024 with the kernel for one sample a block, which 768 takes; the pairwise and the dense head, which take it too.
# OLD=trainer: a second card trainer with the fault of 6 to 31 December, which must fail where that kernel runs (so the test can see it) and pass elsewhere.
cd ~/agent-runs/cheap || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024; unset NNUE_CUDA_REL
CPU=${CPU:-bin16/nnue-trainer} NEW=${NEW:-bin16/nnue-trainer-cuda} O=${O:-widths}; mkdir -p $O
C="--data $HOME/rustduck-data/ci9/s95.rfp --val $HOME/agent-runs/net-inputs/sm.dat --buckets 8 --threads 2 --stream-stride 4 --loader-threads 0 --shuffle-buffer 262144 --epoch-size 400000000 --epochs 10 --batch 16384 --lr 1e-3 --lr-end 1e-5 --lambda 0.5 --seed 1 --half"
CASES="512:pairwise-skip 768:pairwise-skip 1024:pairwise-skip 1536:pairwise-skip 768:pairwise 512:dense"
bad() { echo "WIDTHS_FAILED $*"; exit 1; }
# t TRAINER NAME WIDTH:HEAD ARGS...
t() { local g=$1 o=$O/$2 w=${3%:*} h=${3#*:}; shift 3; timeout 170 nice -n 19 taskset -c 4-7 $g train $C --hidden $w --head $h "$@" --out $o.bin > $o.log 2>&1 || bad "$o: $(tail -1 $o.log | cut -c1-200)"; }
name() { echo ${1/:/-}; }
pair() { t $1 $2-8 $3 --max-batches 8 --checkpoint /dev/null; t $1 $2-1 $3 --max-batches 1 --init $O/cpu-$(name $3)-8.bin --checkpoint $O/$2-1.ck; }
case $1 in
  cpu) for c in $CASES; do pair $CPU cpu-$(name $c) $c; done; echo CPU_DONE;;
  card)
    for c in $CASES; do pair $NEW new-$(name $c) $c; done
    NNUE_CUDA_NO_HG=1 pair $NEW new1-1024-pairwise-skip 1024:pairwise-skip
    [ -n "$OLD" ] && { for c in 1024:pairwise-skip 768:pairwise-skip 512:dense; do pair $OLD old-$(name $c) $c; done; NNUE_CUDA_NO_HG=1 pair $OLD old1-1024-pairwise-skip 1024:pairwise-skip; }
    n=0
    cmpr() { python3 ckptcmp.py $O/$1 $O/$2; }
    for c in $CASES; do c=$(name $c); cmpr cpu-$c new-$c || n=$((n + 1)); done
    cmpr cpu-1024-pairwise-skip new1-1024-pairwise-skip || n=$((n + 1))
    if [ -n "$OLD" ]; then
      cmpr cpu-1024-pairwise-skip old-1024-pairwise-skip || n=$((n + 1))
      for p in 768-pairwise-skip:old-768-pairwise-skip 512-dense:old-512-dense 1024-pairwise-skip:old1-1024-pairwise-skip; do cmpr cpu-${p%:*} ${p#*:} && { echo "the old trainer should differ here"; n=$((n + 1)); }; done
    fi
    [ $n = 0 ] && echo WIDTHS_OK || bad "$n comparisons not as they should be";;
  *) exit 2;;
esac
