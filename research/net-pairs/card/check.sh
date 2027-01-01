#!/bin/bash
# commit-check: no training: the trainer with all pairs on the card, some minutes, inside a turn. Last line: CHECKS OK or CHECKS FAILED.
# REHEARSE=1: no card: the CPU trainer stands in for all three, a few batches each, and the host checks read lines made up here: does the script itself work?
# check.sh SWITCHES: the arm's: "--pawn-pairs near --pair-cols 64 --hot files --hot-side right --ap C --ap-shared"
cd "${NPDIR:-$HOME/agent-runs/net-pairs}" || exit 1
export LD_LIBRARY_PATH=$HOME/cuda-12.8/targets/x86_64-linux/lib:/usr/lib/wsl/lib NNUE_CUDA_HEAD_CH=1024 NNUE_CUDA_REL=f,a
D=~/rustduck-data N="nice -n 19 taskset -c 4-7" OLD=~/agent-runs/pairs-files/bin16/nnue-trainer-cuda NEW=bin16/nnue-trainer-cuda CPU=bin16/nnue-trainer FEW=60 MANY=400 SIX=6 FORTY=40
[ -n "$REHEARSE" ] && echo "REHEARSAL, NOT A RESULT: no card, host checks made up" && OLD=$CPU NEW=$CPU FEW=2 MANY=2 SIX=1 FORTY=2
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 6830000000 --stream-stride 4 --loader-threads 0 --hidden 1024 --buckets 8 --threads 2 --head pairwise-skip --king-buckets kb64-a --factorise --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val $HOME/agent-runs/net-inputs/sm.dat --init $HOME/agent-runs/rel-full/warm1024/net/net.bin --shuffle-buffer 1048576 --rel full --rel-width 512 --half --rel-clip 127"
S="--batch 16384 --lr 2e-4 --lr-end 1e-6"
B="--pawn-pairs near --pair-cols 64 --hot files --hot-side right"; X="$*"; A=${X#"$B"}
case "$A" in " --ap "*) ;; *) echo "CHECKS FAILED: switches $*"; exit 1;; esac
clean() { for x in off0 off1 host held list one two cpu card; do for e in "" .e1; do rm -f chk/net-$x$e.bin chk/net-$x$e.bin.rel chk/net-$x$e.bin.ap; done; done; }
bad() { clean; echo "CHECKS FAILED: $*"; exit 1; }
t() { local g=$1 o=$2; shift 2; timeout --foreground ${LIMIT:-240} $N $g train $C "$@" --out "chk/net-$o.bin" > "chk/$o.log" 2>&1 || bad "$o: $(grep -v '^progress' "chk/$o.log" | tail -1 | cut -c1-200)"; }
# Every stage that the host has done again: the facts (an error ends the trainer), the sums, m, v, rows and groups.
# Of the values of the rows that took a step at most 1 in 1,000 may lie more than 2% of a step off (slopes near zero).
host() {
[ -n "$REHEARSE" ] && for i in 1 3 5; do
  echo "ap-check step $i: 7549152 facts agree, forward differs by 1.15e-4 of 1.22e0"
  for x in m v p "group m" "group p"; do echo "ap-check step $i: 268000 rows, $x differs by 3.10e-9 of 2.00e-4; 120 beyond 2% of a step"; done
done >> chk/$1.log
[ -n "$REHEARSE" ] && [ "$2" = held ] && echo "ap-check step 5: hold-back 1.0e-1, host 1.0e-1
ap-check step 5: seen: 900000 of 11000000 row values and 90000 of 1000000 group values would lie beyond 2% of a step without hold-back" >> chk/$1.log
python3 - "$1" "$(sed -E "s/.* --ap ([0-9]+).*/\1/" <<< "$A")" $2 <<'P' || bad "host check $1"
import re, sys
n = f = 0; seen = []
for l in open(f'chk/{sys.argv[1]}.log'):
    if 'ap-check' not in l: continue
    m = re.search(r'forward differs by (\S+) of (\S+)', l)
    if m: f += 1; assert float(m[1]) < 2e-3 * max(1, float(m[2])), l; print(l.strip()); continue
    if 'hold-back ' in l and 'seen:' not in l: print(l.strip()); continue
    if 'seen:' in l: seen.append([int(x) for x in re.search(r'seen: (\d+) of (\d+) row values and (\d+) of (\d+)', l).groups()]); print(l.strip()); continue
    m = re.search(r': (\d+) rows, (.+) differs by (\S+) of (\S+); (\d+) beyond', l); n += 1
    if m[2] in ('p', 'group p'): print(l.strip()); assert int(m[5]) <= 1e-3 * int(m[1]) * 2 * int(sys.argv[2]), l
    else: assert float(m[3]) <= 1e-3 * float(m[4]), l
assert f >= 3 and n >= 9, (f, n)
if sys.argv[3:] == ['held']: x = seen[-1]; assert x[0] > 0.05 * x[1] and x[2] > 0.05 * x[3], ('the check cannot see the hold-back', x)
print('HOST CHECK', sys.argv[1], 'ok')
P
}
# 1. Switch off: pf-s2's trainer, byte for byte.
t $OLD off0 $S $B --max-batches $FEW; t $NEW off1 $S $B --max-batches $FEW
cmp chk/net-off0.bin chk/net-off1.bin && cmp chk/net-off0.bin.rel chk/net-off1.bin.rel && echo "SAME off" || bad "without --ap not the trainer of the control"
# 2. Every stage against the host, from nothing and at some depth of training; and with a list of 20,000 rows.
NNUE_CUDA_AP_CHECK=2 t $NEW host $S $B $A --max-batches $SIX; host host
python3 -c "import random,struct;r=random.Random(3);open('chk/some.ids','wb').write(b''.join(struct.pack('<I',x) for x in sorted(r.sample(range(883584),20000))))"
if [[ "$A" == *--ap-ridge* ]]; then   # strong enough that a wrong decay shows, and not so strong that rows go to zero whatever the gap (review); every batch, with the host's own account of means and steps
  NNUE_CUDA_AP_CHECK=1 t $NEW held $S $B $(sed -E 's/--ap-ridge [0-9]+/--ap-ridge 10000000000/' <<< "$A") --max-batches $SIX; host held held
fi
NNUE_CUDA_AP_CHECK=2 t $NEW list $S $B $A --ap-list chk/some.ids --max-batches $SIX; host list
# 3. The same bytes twice, and the speed.
for x in one two; do NNUE_CUDA_PROF=1 t $NEW $x $S $B $A --max-batches $MANY; done
for e in "" .rel .ap; do cmp chk/net-one.e1.bin$e chk/net-two.e1.bin$e || bad "two runs differ ($e)"; done; echo "SAME twice"
echo "SPEED $(grep -oE '[0-9]+ pos/s ->' chk/two.log | tail -1 | cut -d' ' -f1)"; grep "prof" chk/two.log | tail -1
# 4. Against the CPU trainer, small batches at a high rate: the rows agree closely, and the loss.
for x in cpu card; do g=$NEW; [ $x = cpu ] && g=$CPU; LIMIT=600 t $g $x --batch 4096 --lr 1e-3 --lr-end 1e-3 $B $A --max-batches $FORTY; done
python3 - <<'P' || bad "against the CPU"
import array, re
a, b = (array.array('b', open(f'chk/net-{x}.e1.bin.ap', 'rb').read()) for x in ('cpu', 'card'))
assert len(a) == len(b); ab = aa = bb = d = n = 0
for x, y in zip(a, b):
    if x or y: ab += x * y; aa += x * x; bb += y * y; n += 1; d += abs(x - y) > 1
c = ab / (aa * bb) ** .5; la, lb = (float(re.findall(r'^epoch 1 .* val (\S+)', open(f'chk/{x}.log').read(), re.M)[-1]) for x in ('cpu', 'card'))
print(f'AGREE correlation {c:.5f}, {d} of {n} values more than 1 apart, loss {la} {lb}'); assert c > 0.98 and abs(la - lb) < 2e-3 * la
P
clean; echo "CHECKS OK"
