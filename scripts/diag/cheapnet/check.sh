#!/bin/bash
# commit-check: no training: the trainer with --rel-lean and with 768 columns on the card, a few minutes, inside run.sh's turn. Last line: CHECKS OK or CHECKS FAILED.
cd ~/agent-runs/cheap || exit 1
unset NNUE_CUDA_REL
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data N="nice -n 19 taskset -c 4-7" OLD=~/agent-runs/xray/bin16/nnue-trainer-cuda NEW=bin16/nnue-trainer-cuda CPU=bin16/nnue-trainer
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val ../net-inputs/sm.dat --shuffle-buffer 1048576 --rel full --rel-width 512"
W="--hidden 1024 --init $HOME/agent-runs/rel-full/warm1024/net/net.bin"
S="--half --lr 2e-4 --lr-end 1e-6 --rel-clip 127"
clean() { rm -f chk/*.bin chk/*.rel; }
bad() { clean; echo "CHECKS FAILED: $*"; exit 1; }
t() { local g=$1 o=$2; shift 2; timeout ${LIMIT:-300} $N $g train $C "$@" --out chk/$o.bin > chk/$o.log 2>&1 || bad "$o: $(grep -v '^progress' chk/$o.log | tail -1 | cut -c1-200)"; [ -s chk/$o.bin.rel ] || bad "$o wrote no rows"; }
same() { cmp chk/$1.bin chk/$2.bin && cmp chk/$1.bin.rel chk/$2.bin.rel && echo "SAME $1 $2" || bad "$1 and $2 differ"; }
speed() { echo "SPEED $1 $(grep -oE '[0-9]+ pos/s ->' chk/$1.log | tail -1 | cut -d' ' -f1)"; }
host() { awk '/rel-check/ { n++; for (i = 1; i < NF; i++) if ($i == "diff") { if ($(i+1) > 1e-4 * ($(i+3) + 0)) b = 1 } } END { exit !(n >= 4 && !b) }' chk/$1.log && echo "HOST CHECK $1 ok" || bad "host check $1"; }
# 1. switch off: the control's trainer, byte for byte
NNUE_CUDA_REL=f,a t $OLD off0 $W $S --max-batches 60; NNUE_CUDA_REL=f,a t $NEW off1 $W $S --max-batches 60; same off0 off1
# 2. fewer relations: forward and backward against the host, plain against fast, the card against the CPU trainer
NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=f,a t $NEW host $W $S --rel-lean --max-batches 6; host host
t $NEW plain $W $S --rel-lean --max-batches 400; speed plain
NNUE_CUDA_REL=f,a t $NEW fast $W $S --rel-lean --max-batches 400; speed fast; same plain fast
t $NEW clip $W --lr 1e-2 --lr-end 1e-2 --rel-clip 20 --rel-lean --max-batches 24
LIMIT=1500 t $CPU cpu $W --lr 1e-2 --lr-end 1e-2 --rel-clip 20 --rel-lean --max-batches 24
python3 ../net-inputs/cmp2.py chk/cpu.bin.rel chk/clip.bin.rel 20 || bad "against the CPU"
# 3. 768 columns, from random weights: the same checks
NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=f,a t $NEW host768 --hidden 768 $S --max-batches 6; host host768
t $NEW plain768 --hidden 768 $S --max-batches 400; speed plain768
NNUE_CUDA_REL=f,a t $NEW fast768 --hidden 768 $S --max-batches 400; speed fast768; same plain768 fast768
clean; echo "CHECKS OK"
