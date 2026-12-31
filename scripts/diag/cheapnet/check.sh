#!/bin/bash
# commit-check: no training: the trainer with --rel-lean and with 768 columns on the card, a few minutes, inside run.sh's turn.
# check.sh ARM...: a line "OK ARM" for each arm that may be trained, "FAILED ARM: why" for the others, so a fault of one does not stop the other. h768-s1 comes first whatever the order.
cd ~/agent-runs/cheap || exit 1
unset NNUE_CUDA_REL
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
H=~/agent-runs/net-heads/bin16 W1=~/agent-runs/rel-full/warm1024
D=~/rustduck-data N="nice -n 19 taskset -c 4-7" OLD=~/agent-runs/xray/bin16/nnue-trainer-cuda NEW=bin16/nnue-trainer-cuda CPU=bin16/nnue-trainer
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val ../net-inputs/sm.dat --shuffle-buffer 1048576 --rel full --rel-width 512"
W="--hidden 1024 --init $HOME/agent-runs/rel-full/warm1024/net/net.bin"
S="--half --lr 2e-4 --lr-end 1e-6 --rel-clip 127"
clean() { rm -f chk/*.bin chk/*.rel; }
bad() { clean; echo "FAILED ${ARM:-all}: $*"; exit 1; }
t() { local g=$1 o=$2; shift 2; timeout ${LIMIT:-300} $N $g train $C "$@" --out chk/$o.bin > chk/$o.log 2>&1 || bad "$o: $(grep -v '^progress' chk/$o.log | tail -1 | cut -c1-200)"; [ -s chk/$o.bin.rel ] || bad "$o wrote no rows"; }
same() { cmp chk/$1.bin chk/$2.bin && cmp chk/$1.bin.rel chk/$2.bin.rel && echo "SAME $1 $2" || bad "$1 and $2 differ"; }
speed() { echo "SPEED $1 $(grep -oE '[0-9]+ pos/s ->' chk/$1.log | tail -1 | cut -d' ' -f1)"; }
# losses A B MOST: training and validation loss (also of the rounded net) of the CPU trainer and of the card
losses() { local v; v=$(for l in chk/$1.log chk/$2.log; do grep -oE 'train [0-9.]+ val [0-9.]+ \(quantized [0-9.]+' $l | tail -1 | tr -dc '0-9. \n'; done | awk -v m=$3 'NR == 1 { a = $1; b = $2; c = $3 } NR == 2 && NF == 3 { n = 1; x = $1 - a; y = $2 - b; z = $3 - c; if (x < 0) x = -x; if (y < 0) y = -y; if (z < 0) z = -z; ok = x <= m && y <= m && z <= m; print a, $1, b, $2, c, $3 } END { exit !(n && ok) }') && echo "LOSSES $1 $2 $v" || bad "losses of $1 and $2: ${v:-missing}"; }
host() { awk '/rel-check/ { n++; for (i = 1; i < NF; i++) if ($i == "diff") { if ($(i+1) > 1e-4 * ($(i+3) + 0)) b = 1 } } END { exit !(n >= 4 && !b) }' chk/$1.log && echo "HOST CHECK $1 ok" || bad "host check $1"; }
# Without this nothing may be trained: the switch off is the control's trainer, byte for byte
NNUE_CUDA_REL=f,a t $OLD off0 $W $S --max-batches 60; NNUE_CUDA_REL=f,a t $NEW off1 $W $S --max-batches 60; same off0 off1
h768() {
  # 768 columns take an older kernel for the small layers. From 6 to 31 December it read three of them from unwritten memory (mended on h768-fix-1231; widths.sh compares every layer's gradient at four widths).
  # So the warm start takes our trainer, not that of net-heads: first the two byte for byte where that one was right, at 1,024 columns; then 8 batches at 768 on the CPU and on the card, the same losses, as the warm start does it and as the arm does it.
  mapfile -t DATA < $W1/chain.args
  local g; warm() { local g=$1 o=$2; shift 2; timeout 900 $N $g train "${DATA[@]}" --buckets 8 --threads 2 --stream-stride 4 --loader-threads 0 --epoch-size 400000000 --seed 1 --head pairwise-skip --half --val $D/val-g13.bin --checkpoint /dev/null \
      --shuffle-buffer 1048576 --epochs 10 --lr 1e-3 --lr-end 1e-5 "$@" --out chk/$o.bin > chk/$o.log 2>&1 || bad "$o: $(grep -v '^progress' chk/$o.log | tail -1 | cut -c1-200)"; }
  warm $H/nnue-trainer-cuda warm0 --hidden 1024 --max-batches 60; warm $NEW warm1 --hidden 1024 --max-batches 60; cmp chk/warm0.bin chk/warm1.bin && echo "SAME warm0 warm1" || bad "warm0 and warm1 differ"
  for g in nnue-trainer nnue-trainer-cuda; do warm bin16/$g warm-$g --hidden 768 --max-batches 8; done
  losses warm-nnue-trainer warm-nnue-trainer-cuda 0.000002
  LIMIT=1500 t $CPU cpu768 --hidden 768 $S --max-batches 8; NNUE_CUDA_REL=f,a t $NEW card768 --hidden 768 $S --max-batches 8; losses cpu768 card768 0.00001
  NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=f,a t $NEW host768 --hidden 768 $S --max-batches 6; host host768
  t $NEW plain768 --hidden 768 $S --max-batches 400; speed plain768
  NNUE_CUDA_REL=f,a t $NEW fast768 --hidden 768 $S --max-batches 400; speed fast768; same plain768 fast768
}
lean() {
  NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=f,a t $NEW host $W $S --rel-lean --max-batches 6; host host
  t $NEW plain $W $S --rel-lean --max-batches 400; speed plain
  NNUE_CUDA_REL=f,a t $NEW fast $W $S --rel-lean --max-batches 400; speed fast; same plain fast
  t $NEW clip $W --lr 1e-2 --lr-end 1e-2 --rel-clip 20 --rel-lean --max-batches 24
  LIMIT=1500 t $CPU cpu $W --lr 1e-2 --lr-end 1e-2 --rel-clip 20 --rel-lean --max-batches 24
  python3 ../net-inputs/cmp2.py chk/cpu.bin.rel chk/clip.bin.rel 20 || bad "against the CPU"
}
for ARM in h768-s1 lean-s1; do
  case " $* " in *" $ARM "*) (${ARM%-s1}) && echo "OK $ARM";; esac
  clean
done
echo CHECKS_END
