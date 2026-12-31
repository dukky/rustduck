#!/bin/bash
# commit-check: warm start of the 768-wide net, about 30 min on the 1080 Ti: rel-full/warm1024.sh with another width and our trainer (net-heads' is wrong at 768 columns, see check.sh; at 1,024 the two write the same bytes): 122 files in the same order, seed, rates.
# Called by run.sh, inside its turn on the card (which holds nets-gpu.lock).
cd ~/agent-runs/cheap && mkdir -p warm768 && cd warm768 || exit 1
B=~/agent-runs/cheap/bin16; D=~/rustduck-data; W=~/agent-runs/rel-full/warm1024
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024; unset NNUE_CUDA_REL
say() { echo "$(date -u +%FT%TZ) $*" | tee -a warm.log; }; fail() { say "WARM FAILED: $*"; exit 1; }
[ -s m1.bin ] && [ -s done.txt ] && [ "$(sha256sum m1.bin | cut -c1-64)" = "$(cat done.txt)" ] && { say "already there"; exit 0; }
mapfile -t DATA < $W/chain.args; [ ${#DATA[@]} = 244 ] || fail "not 122 files in chain.args"
for f in "${DATA[@]}"; do [ "$f" = --data ] || [ -s "$f" ] || fail "missing $f"; done
C=(--hidden 768 --buckets 8 --threads 2 --stream-stride 4 --loader-threads 0 --epoch-size 400000000 --seed 1 --head pairwise-skip --half --val $D/val-g13.bin --checkpoint /dev/null --shuffle-buffer 67108864)
train() { local o=$1; shift; nice -n 19 ionice -c 3 taskset -c 4-7 $B/nnue-trainer-cuda train "${DATA[@]}" "${C[@]}" "$@" --out $o.bin > $o.log 2>&1 || fail "$o: $(grep -v ^progress $o.log | tail -1 | cut -c1-200)"; }
say "plain starts"; train plain --epochs 10 --lr 1e-3 --lr-end 1e-5; say "plain: $(grep '^epoch 10 ' plain.log | cut -c1-110) (1,024 wide: val 0.019813)"
train m1 --king-buckets m1 --epochs 1 --lr 2e-4 --lr-end 1e-5 --keep-best --init plain.bin
sha256sum m1.bin | cut -c1-64 > done.txt
say "WARM DONE m1: $(grep '^epoch 1 ' m1.log | cut -c1-110) (1,024 wide: val 0.020203) sha256=$(cat done.txt)"
