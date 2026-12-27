#!/bin/bash
# commit-check: no training: short checks of the relation trainers on the card, about 5 minutes, inside run2.sh's turn. Last line: USE <trainer>.
cd ~/agent-runs/net-inputs || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data; N="nice -n 19 taskset -c 4-7"; B=~/agent-runs/net-clip/bin; OLD=~/agent-runs/q4-merge/bin/nnue-trainer-cuda; REL=$PWD/bin/nnue-trainer-cuda; K=~/agent-runs/net-clip/chk
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --hidden 1536 --buckets 8 --threads 2 --head pairwise --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val sm.dat --init $D/block2/Hm1.bin --shuffle-buffer 1048576"
S="--half --lr 2e-4 --lr-end 1e-6"; W="--rel full --rel-width"
t() { local g=$1 o=$2; shift 2; timeout 240 $N $g train $C "$@" --out $K/$o.bin > $K/$o.log 2>&1 || { echo "FAILED $o: $(grep -v '^progress' $K/$o.log | tail -1)"; return 1; }; }
same() { cmp $K/$1.bin $K/$2.bin && { [ ! -e $K/$1.bin.rel ] || cmp $K/$1.bin.rel $K/$2.bin.rel; } && echo "SAME $1 $2" || { echo "DIFFERENT $1 $2"; return 1; }; }
date -u +%T; t $OLD off0 $S --max-batches 60; t $REL rel0 $S --max-batches 60 $W 512
passes() { local g=$1 n=$2
  t $g off$n $S --max-batches 60 && same off0 off$n || return 1
  t $g rel$n $S --max-batches 60 $W 512 && same rel0 rel$n || return 1
  NNUE_CUDA_REL_CHECK=2 t $g host$n $S --max-batches 6 $W 256 --rel-clip 127 || return 1
  awk '/rel-check/ { n++; for (i = 1; i < NF; i++) if ($i == "diff") { if ($(i+1) > 1e-4 * ($(i+3) + 0)) bad = 1 } } END { exit !(n >= 4 && !bad) }' $K/host$n.log && echo "HOST CHECK ok $n" || { echo "BAD host check $n"; return 1; }
  # a box of 20 at a high rate, so that it binds; the CPU trainer's nets of the same batches were made before
  t $g clip$n --lr 1e-2 --lr-end 1e-2 --max-batches 24 $W 256 --rel-clip 20 || return 1
  python3 cmp2.py $K/cpu.bin.rel $K/clip$n.bin.rel 20 || { echo "BAD clip $n"; return 1; }
  # a start with 3,953 values beyond the box
  t $g start$n --lr 1e-4 --lr-end 1e-4 --max-batches 6 $W 512 --rel-clip 127 --init run/rel512/net.bin || return 1
  python3 cmp2.py $K/cpustart.bin.rel $K/start$n.bin.rel 127 || { echo "BAD clipped start $n"; return 1; }; }
use=; for g in "$B/nnue-trainer-cuda fast" "$B/cuda-clip1 plain"; do set -- $g; passes $1 $2 && { use=$1; break; }; done
date -u +%T
for g in "$REL old" "$use new"; do set -- $g; for w in 256 512; do [ -x "$1" ] && NNUE_CUDA_PROF=1 t $1 sp-$2-$w $S --max-batches 500 $W $w && { grep prof $K/sp-$2-$w.log; echo "SPEED $2 $w $(grep -oE '[0-9]+ pos/s ->' $K/sp-$2-$w.log | cut -d' ' -f1)"; }; done; done
[ -x "$use" ] && for w in 256 512; do NNUE_CUDA_REL_ROWS=1 NNUE_CUDA_PROF=1 t $use sp-rows-$w $S --max-batches 500 $W $w && grep prof $K/sp-rows-$w.log; done
rm -f $K/off*.bin $K/rel*.bin* $K/host*.bin* $K/clip*.bin* $K/start*.bin* $K/sp-*.bin*; date -u +%T
[ -n "$use" ] && echo "USE $use"
