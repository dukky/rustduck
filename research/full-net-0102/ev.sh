#!/bin/bash
cd /tmp/fn; mkdir -p out
for n in bl main c1 c2 tiny e32 e4; do for f in data/*.rfp data/val-g1[01].bin data/val-t80-mar.bin; do b=$(basename $f); b=${b%.rfp}; b=${b%.bin}
 until [ -s nets/tiny.bin ] || [ $n = bl ] || [ $n = main ]; do sleep 3; done; k="--king-buckets kb64-a --rel full --rel-width 512"; [ $n = tiny ] && k="--king-buckets m1"
 [ -s out/$b.$n ] || { nice ./tgt/release/nnue-trainer evals --net nets/$n.bin --data $f --out out/$b.$n --threads 2 --head pairwise-skip $k > out/log 2>&1 || { echo FAIL $n $b; tail -3 out/log; exit 1; }; }; done; echo $n $(date -u +%T); done; echo ALLDONE
