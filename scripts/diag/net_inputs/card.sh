#!/bin/bash
# commit-check: no training: 12 minutes at most on the card, tests the new kernels and times them; coordinator's yes 26 Dec 20:03
cd ~/agent-runs/net-inputs || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; N="nice -n 19 taskset -c 4-7"; G=bin/nnue-trainer-cuda; OLD=~/agent-runs/q4-merge/bin/nnue-trainer-cuda; mkdir -p chk
B="--epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val sm.dat --init $D/block2/Hm1.bin --shuffle-buffer 1048576"
one="--data $D/ci9/s95.rfp"
say() { echo "$(date -u +%T) $*"; }
say "1: off = the control's trainer"
for t in $OLD $G; do n=chk/off-$([ $t = $G ] && echo new || echo old); $N $t train $one $B --half --lr 2e-4 --lr-end 1e-6 --max-batches 60 --out $n.bin > $n.log 2>&1; done
cmp chk/off-old.bin chk/off-new.bin && say "SAME off" || { say "DIFFERENT off"; tail -2 chk/off-*.log; }
say "2: relations, 24 batches, to compare with the CPU's r.bin"
$N $G train $one $B --lr 1e-2 --lr-end 1e-2 --max-batches 24 --rel full --rel-width 512 --out chk/rg.bin 2>&1 | tail -2
say "3: wide, host check of the row terms"
NNUE_CUDA_THR_CHECK=10 $N $G train $one $B --lr 1e-2 --lr-end 1e-2 --max-batches 24 --wide --out chk/wg.bin 2>&1 | grep -E "thr-check|epoch|panicked"
say "4: speed"
for f in "" "--wide" "--rel full --rel-width 512" "--rel full --rel-width 256" "--rel full"; do
  ( sleep 25; /usr/lib/wsl/lib/nvidia-smi --query-gpu=memory.used,power.draw --format=csv,noheader ) &
  say "speed [$f]"; NNUE_CUDA_PROF=1 $N $G train $one $B --half --lr 2e-4 --lr-end 1e-6 --max-batches 700 $f --out chk/sp.bin 2>&1 | grep -E "prof|epoch 1|panicked"; wait
done
rm -f chk/sp.* chk/off-*.bin; say CARD_TEST_DONE
