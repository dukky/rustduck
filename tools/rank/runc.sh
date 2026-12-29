#!/bin/bash
cd ~/tac1229/B || exit 1; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; mkdir -p bins out nets
[ -d bw ] || git clone -q https://github.com/dukky/rustduck.git bw
while read s nets; do
  if [ ! -x bins/$s ]; then
    (cd bw && (git cat-file -e $s 2>/dev/null || git fetch -q origin $(grep ^$s ../full.txt | cut -d' ' -f1)) && git checkout -q -f $(grep ^$s ../full.txt) && python3 ../patch.py . && nice cargo build --release -j2 > ../out/build-$s.log 2>&1 && cp target/release/rustduck ../bins/$s) || { echo "BUILD FAIL $s"; continue; }
  fi
  for n in $nets; do
    [ -f out/$n.done ] && continue
    h=$(grep "^$n " b_ids.txt | cut -d' ' -f2); f=$HOME/obworker/src/Client/Networks/$h; [ -s "$f" -a -n "$h" ] || f=$PWD/nets/$n
    [ $n = EMBED ] || [ -s $f ] || { echo "wait $n"; continue; }
    { echo "setoption name Hash value 1"; [ $n != EMBED ] && echo "setoption name EvalFile value $f"; echo "childq pos.txt"; echo "evalf val.fen"; echo quit; } | ./bins/$s > out/$n.txt 2> out/$n.err
    echo "$s $n $(grep -c '^Q' out/$n.txt) $(grep -c '^V' out/$n.txt) $(grep -m1 -i 'evalfile.*err\|loaded' out/$n.txt | cut -c1-120)"; touch out/$n.done
  done
done < plan.txt; echo ALLDONE
