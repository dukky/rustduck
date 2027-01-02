#!/bin/bash
# commit-check: no net is trained: a few dozen batches a run, under 3 minutes of the card a part; the alternative is an unchecked trainer
# check.sh PART: cpu (no card, first), then off, host, same, reload, fold, speed on the card, each through turn.sh. Last line: PART OK or PART FAILED.
# --rel-shared on the card at full width: 1,024 columns, relations on 512, pawn pairs on the others.
cd ~/agent-runs/rel-shared || exit 1
unset NNUE_CUDA_REL
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024
D=~/rustduck-data N="nice -n 19 taskset -c 4,5" OLD=~/agent-runs/pawn-pairs/bin16/nnue-trainer-cuda NEW=bin/nnue-trainer-cuda CPU=bin/nnue-trainer part=$1; t0=$SECONDS
K="--checkpoint /dev/null --epochs 1 --epoch-size 6830000000"
C="--data $D/ci9/s95.rfp --stream-stride 4 --loader-threads 0 --hidden 1024 --buckets 8 --threads 2 --head pairwise-skip --batch 16384 --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --val $HOME/agent-runs/net-inputs/sm.dat --init $HOME/agent-runs/rel-full/warm1024/net/net.bin --shuffle-buffer 1048576 --rel full --rel-width 512"
S="--half --lr 2e-4 --lr-end 1e-6 --rel-clip 127"
P="--pawn-pairs near" R="--rel-shared --rel-ridge 100000"
made=
clean() { for x in $made; do rm -f "chk/net-$x.bin" "chk/net-$x.bin.rel"; for e in 1 2 3; do rm -f "chk/net-$x.e$e.bin" "chk/net-$x.e$e.bin.rel"; done; done; }
bad() { clean; echo "$part FAILED: $*"; exit 1; }
t() { local g=$1 o=$2; shift 2; made="$made $o"; timeout ${LIMIT:-120} $N $g train $C "$@" --out "chk/net-$o.bin" > "chk/$o.log" 2>&1 || bad "$o: $(grep -v '^progress' "chk/$o.log" | tail -1 | cut -c1-200)"; [ -s "chk/net-$o.bin.rel" ] || bad "$o wrote no rows"; }
same() { cmp "chk/net-$1.bin" "chk/net-$2.bin" && cmp "chk/net-$1.bin.rel" "chk/net-$2.bin.rel" && echo "SAME $1 $2" || bad "$1 and $2 differ"; }
differ() { cmp -s "chk/net-$1.bin.rel" "chk/net-$2.bin.rel" && bad "$1 and $2 are equal, so the switch does nothing"; echo "APART $1 $2"; }
speed() { echo "SPEED $1 $(grep -oE '[0-9]+ pos/s ->' "chk/$1.log" | tail -1 | cut -d' ' -f1)"; }
host() { awk '/rel-check (forward|backward)/ { n++; for (i = 1; i < NF; i++) if ($i == "diff") { if ($(i+1) > 1e-4 * ($(i+3) + 0)) b = 1 } } /rel-check step.*(own|group):/ { s++ } END { exit !(n >= 6 && s >= 6 && !b) }' "chk/$1.log" && echo "HOST CHECK $1 ok" || bad "host check $1"; }
case $part in
cpu) # the reference, at a high rate and a tight limit, no card
  [ "$(df --output=avail -BG / | tail -1 | tr -dc 0-9)" -ge 27 ] || bad disk
  LIMIT=1500 t $CPU cpu $K --lr 1e-2 --lr-end 1e-2 --rel-clip 20 $P $R --max-batches 24; made=;;
off) # 1. switch off: the trainer that made pairs-s2, byte for byte, with its own settings and with the plain kernels
  NNUE_CUDA_REL=f,a t $OLD offa0 $K $S $P --max-batches 60; NNUE_CUDA_REL=f,a t $NEW offa1 $K $S $P --max-batches 60; same offa0 offa1
  t $OLD off0 $K $S $P --max-batches 30; t $NEW off1 $K $S $P --max-batches 30; same off0 off1
  NNUE_CUDA_REL=f,a t $OLD nop0 $K $S --max-batches 30; NNUE_CUDA_REL=f,a t $NEW nop1 $K $S --max-batches 30; same nop0 nop1;;
host) # 2. merged rows, sums, slopes and steps of own and group rows against the host, batches 1, 3, 5
  NNUE_CUDA_REL_CHECK=2 NNUE_CUDA_REL=f,a t $NEW hosta $K $S $P $R --max-batches 6; host hosta; grep rel-check chk/hosta.log
  # the same with a hold-back 100,000 times as strong, every batch, so that the check can see it
  NNUE_CUDA_REL_CHECK=1 NNUE_CUDA_REL=f,a t $NEW hostr $K $S $P --rel-shared --rel-ridge 1e10 --max-batches 6; host hostr; grep 'without it' chk/hostr.log
  awk '/without it/ { k++; if ($(NF-8) > 1000 && $(NF-5) > 100) n++ } END { exit !(k == 6 && n >= 4) }' chk/hostr.log || bad "the hold-back does too little for the check to see it"
  # 6. against the CPU trainer's net of `cpu`; the pawn pairs' rows by themselves too
  [ -s chk/net-cpu.bin.rel ] || bad "run cpu first"
  t $NEW clip $K --lr 1e-2 --lr-end 1e-2 --rel-clip 20 $P $R --max-batches 24
  python3 ~/agent-runs/net-inputs/cmp2.py chk/net-cpu.bin.rel chk/net-clip.bin.rel 20 || bad "against the CPU"
  for x in cpu clip; do tail -c $((906 * 1024)) chk/net-$x.bin.rel > chk/pairs-$x; done
  python3 ~/agent-runs/net-inputs/cmp2.py chk/pairs-cpu chk/pairs-clip 20 || bad "pair rows against the CPU"; rm -f chk/pairs-cpu chk/pairs-clip; grep -h ^epoch chk/cpu.log chk/clip.log | cut -c1-110;;
same) # 3. every way of the equivalent kernels, a catch-up of everything every few batches, and a second run: the same bytes
  NNUE_CUDA_REL=f,a t $NEW fast $K $S $P $R --max-batches 100; NNUE_CUDA_REL=f,a t $NEW again $K $S $P $R --max-batches 100; same fast again
  t $NEW plain $K $S $P $R --max-batches 100; same fast plain
  NNUE_CUDA_LAZY_CAP=16 NNUE_CUDA_REL=a t $NEW lazy $K $S $P $R --max-batches 100; same fast lazy
  NNUE_CUDA_REL=f,a t $NEW noridge $K $S $P --rel-shared --max-batches 100; NNUE_CUDA_REL=f,a t $NEW strong $K $S $P --rel-shared --rel-ridge 1e10 --max-batches 100; differ strong noridge
  NNUE_CUDA_REL=f,a t $NEW noshare $K $S $P --max-batches 100; differ noridge noshare
  python3 -I -c 'import array,sys
a=array.array("h"); a.frombytes(open("chk/net-fast.bin.rel","rb").read()); p=a[75040*512:]
print("ROWS", len(a)//512, "within", min(a), max(a), "pair rows with weights", sum(1 for r in range(906) if any(p[r*512:(r+1)*512]))); sys.exit(len(a)!=75946*512 or max(a)>127 or min(a)<-127)' || bad "rows of the file"
  mkdir -p eng; cp chk/net-fast.bin eng/card.bin; cp chk/net-fast.bin.rel eng/card.bin.rel;;   # for agree.sh
reload) # 4. three epochs in one go, and the same read back from the checkpoint after each; then a process of its own goes on from one
  [ "$(df --output=avail -BG / | tail -1 | tr -dc 0-9)" -ge 27 ] || bad disk
  E="--epochs 3 --epoch-size 500000"; export NNUE_CUDA_REL=f,a
  t $NEW go $E --checkpoint /dev/null $S $P $R; NNUE_CKPT_RELOAD=1 t $NEW back $E --checkpoint chk/back.ckpt $S $P $R; same go back; grep -c "read back" chk/back.log
  t $NEW on --epochs 4 --epoch-size 500000 --checkpoint /dev/null --resume chk/back.ckpt $S $P $R
  echo "last epoch:  $(grep '^epoch 3' chk/back.log | cut -c1-90)"; echo "started from: $(grep '^start' chk/on.log)"; grep '^epoch' chk/on.log | cut -c1-90
  timeout 60 $N $NEW train $C --epochs 4 --epoch-size 500000 --checkpoint /dev/null --resume chk/back.ckpt $S $P --max-batches 1 --out chk/net-no.bin > chk/no.log 2>&1 && bad "a checkpoint with group rows was read without the switch"; grep -o "checkpoint does not match.*" chk/no.log | cut -c1-100
  rm -f chk/back.ckpt chk/back.ckpt.shared;;
fold) # the merged rows where the limit binds, and the file against own and group rows added up by a script that knows nothing of the trainer's code
  [ "$(df --output=avail -BG / | tail -1 | tr -dc 0-9)" -ge 27 ] || bad disk
  # the hold-back goes by K / positions of the run: 7e5 here pulls as hard as 1e10 in the other parts
  NNUE_CUDA_REL_CHECK=12 NNUE_CUDA_REL=f,a t $NEW fold --epochs 1 --epoch-size 500000 --checkpoint chk/fold.ckpt --half --lr 1e-2 --lr-end 1e-2 --rel-clip 20 $P --rel-shared --rel-ridge 7e5; host fold; grep -E 'merged|own:|group:|without' chk/fold.log | cut -c1-170
  timeout 100 python3 -I fold.py chk/fold.ckpt chk/net-fold.bin.rel 20; rc=$?; rm -f chk/fold.ckpt chk/fold.ckpt.shared; [ $rc = 0 ] || bad "the file is not own row + group row";;
speed) # 5. alone on the card, in turns
  export NNUE_CUDA_REL=f,a
  for i in 1 2 3; do t $NEW ctl$i $K $S $P --max-batches 600; speed ctl$i; t $NEW shr$i $K $S $P $R --max-batches 600; speed shr$i; done
  t $NEW nor1 $K $S $P --rel-shared --max-batches 600; speed nor1;;
*) bad "which part?";;
esac
clean; echo "$part OK, $((SECONDS - t0)) s"
