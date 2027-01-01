#!/bin/bash
# speed.sh: engines of every layout with the same values (engines.py), then CPU time a node of each against today's layout. commit-check: owner's question on input buckets, one server, under 2 h
cd ~/buckets; L=${L:-a64 m1x b5 k16 c32 n122 f128}
[ -s shares.txt ] || { bin/t16 remap --net nets/full.bin --from kb64-a --king-buckets file:lay/m1x --buckets 8 --head pairwise-skip --data data/H.bin --out tmp1.bin | grep "^block  0" | sed 's/.*from old blocks//' > shares.txt; }
cd eng; [ -s net/nnue.orig ] || { cp net/nnue.bin net/nnue.orig; cp net/rel.bin net/rel.orig; cp src/nnue.rs src/nnue.orig; }
for l in $L; do
  [ -s ../bin/e-$l ] && continue
  python3 ../engines.py ../shares.txt ../lay/$l $l || exit 1
  make EXE=../bin/e-$l 2>&1 | grep -E "^error" -A8; echo "$l $(echo bench 11 | ../bin/e-$l | grep searched)"
done
cp ../bin/e-a64 ../bin/e-a64b; cd ..
A=""; for l in a64 a64b ${L#a64}; do A="$A $l=bin/e-$l"; done
echo "== alone"; RAW=speed-raw.jsonl python3 ab.py ${R1:-8} g57.fen 12 2 $A
echo "== on all six processors"; RAW=speed-raw.jsonl python3 ab.py ${R2:-4} g57.fen 12 0,1,2,3,4,5 $A
