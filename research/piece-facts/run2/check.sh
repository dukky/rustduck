#!/bin/bash
# commit-check: no training: the trainer with the facts of pieces on the card, a few minutes, inside run.sh's turn. Last line: CHECKS OK or CHECKS FAILED.
# check.sh SWITCHES: the arm's. Columns that rows do not feed need the lazy step, NNUE_CUDA_REL=a, so "plain" here is a and "fast" f,a. "Off" is the control's own set of switches, checked against the trainer that made it.
cd ~/agent-runs/piece-narrow || exit 1
unset NNUE_CUDA_REL   # run.sh exports it; the plain runs below must be plain
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data N="nice -n 19 taskset -c 4-7" OLD=~/agent-runs/pairs-files/bin16/nnue-trainer-cuda NEW=bin16/nnue-trainer-cuda CPU=bin16/nnue-trainer
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --hidden 1024 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val $HOME/agent-runs/net-inputs/sm.dat --init $HOME/agent-runs/rel-full/warm1024/net/net.bin --shuffle-buffer 1048576 --rel full --rel-width 512"
S="--half --lr 2e-4 --lr-end 1e-6 --rel-clip 127"
P="$*"
OFF="--pawn-pairs near --pair-cols 64 --hot files --hot-side right"
[ "$P" = "--pawn-pairs near --pair-cols 64 --hot files,king,mob,loose --hot-side right --piece-cols 32" ] || { echo "CHECKS FAILED: switches $P"; exit 1; }
REL=75040 PAIRS=906 FILES=72 PIECES=392 ROWS=$((75040 + 906 + 72 + 392))
# The nets of the checks, by name; the trainer also writes one at each epoch's end (.e1).
clean() { for x in off0 off1 offa0 offa1 host hosta plain again fast rows rows0 lazy clip cpu offspeed; do rm -f "chk/net-$x.bin" "chk/net-$x.bin.rel" "chk/net-$x.e1.bin" "chk/net-$x.e1.bin.rel"; done; rm -f chk/joined.bin chk/part-cpu chk/part-clip; }
bad() { clean; echo "CHECKS FAILED: $*"; exit 1; }
t() { local g=$1 o=$2; shift 2; timeout ${LIMIT:-300} $N $g train $C "$@" --out "chk/net-$o.bin" > "chk/$o.log" 2>&1 || bad "$o: $(grep -v '^progress' "chk/$o.log" | tail -1 | cut -c1-200)"; [ -s "chk/net-$o.bin.rel" ] || bad "$o wrote no rows"; rm -f "chk/net-$o.e1.bin" "chk/net-$o.e1.bin.rel"; }
same() { cmp "chk/net-$1.bin" "chk/net-$2.bin" && cmp "chk/net-$1.bin.rel" "chk/net-$2.bin.rel" && echo "SAME $1 $2" || bad "$1 and $2 differ"; }
size() { [ "$(stat -c %s "chk/net-$1.bin.rel")" = $2 ] || bad "$1's rows: $(stat -c %s "chk/net-$1.bin.rel") bytes, not $2"; }
speed() { echo "SPEED $1 $(grep -oE '[0-9]+ pos/s ->' "chk/$1.log" | tail -1 | cut -d' ' -f1)"; }
host() { awk '/rel-check/ { n++; for (i = 1; i < NF; i++) if ($i == "diff") { if ($(i+1) > 1e-4 * ($(i+3) + 0)) b = 1 } } END { exit !(n >= 4 && !b) }' "chk/$1.log" && echo "HOST CHECK $1 ok" || bad "host check $1"; }
mask() {
python3 -I mask.py chk/net-$1.bin.rel || bad "rows stay empty, or stand where they feed nothing"
}
# Steps 5 and 6, for net $1: the new rows learn something, and nothing stands where pairs feed no column
exported() {
mask $1
# 6. the exported net: this engine (AVX-512 and AVX2) against the CPU trainer, 2,000 positions
python3 -I join.py chk/net-$1.bin chk/joined.bin > /dev/null || bad "join"
python3 -I packcmp.py chk/net-$1.bin chk/joined.bin || bad "join.py and net_pack.py differ"
bash agree.sh chk/net-$1.bin chk/joined.bin $P || bad "engine against trainer"
}
# CPUONLY=1: what needs no card (a dry run): a net of the CPU trainer with the arm's switches, its rows, and the engine with it.
[ -n "$CPUONLY" ] && { LIMIT=1500 t $CPU cpu $S $P --max-batches 24; size cpu $((ROWS * 512 * 2)); exported cpu; clean; echo "CPU PART OK"; exit; }
# 1. the facts of pieces off: the trainer that made the control, with the control's switches, byte for byte
NNUE_CUDA_REL=a t $OLD off0 $S $OFF --max-batches 60; NNUE_CUDA_REL=a t $NEW off1 $S $OFF --max-batches 60; same off0 off1; size off1 $((76018 * 512 * 2))
NNUE_CUDA_REL=f,a t $OLD offa0 $S $OFF --max-batches 60; NNUE_CUDA_REL=f,a t $NEW offa1 $S $OFF --max-batches 60; same offa0 offa1; same off1 offa1
# 2. forward (all rows, all 1,024 columns) and backward against the host
NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=a t $NEW host $S $P --max-batches 6; host host; size host $((ROWS * 512 * 2))
NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=f,a t $NEW hosta $S $P --max-batches 6; host hosta
# 3. one relation sum a thread against tiles ("plain" and "fast"); and the other backward kernel
NNUE_CUDA_REL=a NNUE_CUDA_PROF=1 t $NEW plain $S $P --max-batches 400; speed plain
NNUE_CUDA_REL=f,a NNUE_CUDA_PROF=1 t $NEW fast $S $P --max-batches 400; speed fast; same plain fast
NNUE_CUDA_REL=f,a t $NEW again $S $P --max-batches 400; same fast again
NNUE_CUDA_REL=a NNUE_CUDA_REL_ROWS=1 t $NEW rows $S $P --max-batches 60; NNUE_CUDA_REL=a t $NEW rows0 $S $P --max-batches 60; same rows rows0
# 4. the same with a catch-up of everything every few steps
NNUE_CUDA_LAZY_CAP=16 NNUE_CUDA_REL=a t $NEW lazy $S $P --max-batches 400; same plain lazy
# 5. and 6.
exported fast
# 7. against the CPU trainer, at a high rate and a tight limit
NNUE_CUDA_REL=a t $NEW clip --lr 1e-2 --lr-end 1e-2 --rel-clip 20 $P --max-batches 24
LIMIT=1500 t $CPU cpu --lr 1e-2 --lr-end 1e-2 --rel-clip 20 $P --max-batches 24
mask clip; mask cpu
python3 ~/agent-runs/net-inputs/cmp2.py chk/net-cpu.bin.rel chk/net-clip.bin.rel 20 || bad "against the CPU"
# the pairs' rows, and the facts', by themselves: they would hide in the figure above
part() { for x in cpu clip; do tail -c +$(($1 * 1024 + 1)) chk/net-$x.bin.rel | head -c $(($2 * 1024)) > chk/part-$x; done; echo "$3:"; python3 ~/agent-runs/net-inputs/cmp2.py chk/part-cpu chk/part-clip 20 || bad "$3 against the CPU"; }
part $REL $PAIRS pairs; part $((REL + PAIRS)) $FILES files; part $((REL + PAIRS + FILES)) $PIECES pieces
python3 -I nonzero.py chk/net-cpu.bin.rel chk/net-clip.bin.rel || bad "the new rows' values that are not zero, card against CPU"
NNUE_CUDA_REL=f,a NNUE_CUDA_PROF=1 t $NEW offspeed $S $OFF --max-batches 400; speed offspeed
clean; echo "CHECKS OK"
