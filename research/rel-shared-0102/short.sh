#!/bin/bash
# commit-check: small nets of 256 columns, 100 million positions: three on two cores (under an hour), three on the card (2 minutes each in a turn of their own); they
# show whether the card brings the gain and not only the sums, before 3.5 h of the card are spent
# short.sh cpu|card [SEED]: the old recipe, this branch's shared rows, and (cpu) the trainer of net-pairs-0101 whose nets gained; same positions, order, start and rates.
cd ~/agent-runs/rel-shared || exit 1; D=~/rustduck-data; N="nice -n 19 taskset -c 6,7"; s=${2:-1}; mkdir -p short
data=; for i in $(seq 62 118); do [ -f $D/ci9/s$i.rfp ] && data="$data --data $D/ci9/s$i.rfp"; done; for m in 01-jan 02-feb; do data="$data --data $D/t80/t80-2024-$m.rfp"; done
C="$data --stream-stride 4 --loader-threads 0 --shuffle-buffer 8388608 --epochs 1 --epoch-size 100000000 --hidden 256 --buckets 8 --king-buckets kb8m --factorise --mirror --head pairwise-skip --batch 16384 --lr 1e-3 --lr-end 1e-5 --lambda 0.5 --wdl-skip 4 --ft-clip 0.498039 --seed $s --threads 2 --checkpoint /dev/null --rel full --rel-width 128 --rel-clip 127 --pawn-pairs near"
R="--rel-shared --rel-ridge 100000"
t() { local g=$1 o=short/$2-s$s.bin; shift 2; [ -s $o ] && return; $N $g train $C "$@" --out $o > ${o%.bin}.log 2>&1 || { echo "FAILED $o: $(tail -1 ${o%.bin}.log | cut -c1-200)"; exit 1; }; rm -f ${o%.bin}.e1.bin.rel ${o%.bin}.e1.bin; echo "$(date -u +%T) $o $(grep ^epoch ${o%.bin}.log | cut -c1-130)"; }
[ $1 = cpu ] || N="nice -n 19 taskset -c 4,5"
case $1 in
cpu) python3 -I -c 'import array; i=883584; array.array("I", range(i, i+75040)).tofile(open("short/rel.ids","wb"))'
  t bin/np-trainer np --ap 64 --ap-at 0 --ap-rel --ap-mute-rel --ap-shared --ap-list short/rel.ids --ap-ridge 100000
  t bin/nnue-trainer old; t bin/nnue-trainer me $R;;
card) export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024 NNUE_CUDA_REL=f,a
  case $3 in old) t bin/nnue-trainer-cuda cardold --half;; me) t bin/nnue-trainer-cuda cardme --half $R;; esac;;
esac; echo "$1 ${3:-} END"
