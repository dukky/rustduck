#!/bin/bash
# commit-check: code check, no net: 40 batches by each of two CPU trainers, one core, minutes
# The CPU trainer of net-pairs-0101 (relations as a pool, whose nets gained) against --rel-shared on the CPU: same data, same start. One core.
# cross.sh [BATCHES]
cd ~/agent-runs/rel-shared; D=~/rustduck-data; N="nice -n 19 taskset -c 7"; B=${1:-40}
python3 -I -c 'import array; i=883584; array.array("I", range(i, i+75040)).tofile(open("chk/rel.ids","wb"))'
C="--data $D/ci9/s95.rfp --epochs 1 --epoch-size 100000000 --stream-stride 4 --loader-threads 0 --hidden 256 --buckets 8 --threads 1 --head pairwise-skip --batch 16384 --king-buckets kb8m --factorise --mirror --wdl-skip 4 --lambda 0.5 --seed 1 --checkpoint /dev/null --val $HOME/agent-runs/net-inputs/sm.dat --shuffle-buffer 1048576 --rel full --rel-width 128 --rel-clip 127 --pawn-pairs near --lr 1e-3 --lr-end 1e-5 --max-batches $B"
for k in 0 100000 100000000; do
  P=; Q=; [ $k = 0 ] || { P="--ap-ridge $k"; Q="--rel-ridge $k"; }
  $N bin/np-trainer train $C --ap 64 --ap-at 0 --ap-rel --ap-mute-rel --ap-shared --ap-list chk/rel.ids $P --out chk/np.bin > chk/np.log 2>&1
  $N bin/nnue-trainer train $C --rel-shared $Q --out chk/me.bin > chk/me.log 2>&1
  grep -h '^epoch' chk/np.log chk/me.log | cut -c1-120
  python3 -I - <<'P'
import array,glob
f=[x for x in glob.glob('chk/np*.ap')][0]
a=array.array('b'); a.frombytes(open(f,'rb').read())
b=array.array('h'); b.frombytes(open('chk/me.bin.rel','rb').read()); b=b[:75040*128]
assert len(a)==len(b),(len(a),len(b))
d=[abs(x-y) for x,y in zip(a,b)]; n=len(a)
print(f,'values',n,'not zero',sum(x!=0 for x in a),'differ',sum(x>0 for x in d),'by more than 1',sum(x>1 for x in d),'most',max(d),'largest',max(map(abs,a)))
P
done
echo CROSS_END
