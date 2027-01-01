#!/bin/bash
# steps.sh BUDGET [WIDTH], on the server: a list of pairs without classes for BUDGET changes an evaluation (docs/net-pairs-2027-01-01.md, section 3): score the dense net, keep 4 times the
# budget, train on, score, twice, train on, score, the budget. Lists: lists/p4-B.ids, p2-B.ids, steps-B.ids; also one-B.ids, the choice in one step.
cd ~/netpairs; mkdir -p lists; B=$1; T=./nnue-trainer4; D="--data data/train8 --stream-stride 8"
S="--buckets 8 --king-buckets kb8m --factorise --head pairwise-skip --mirror --lambda 0.5 --wdl-skip 4 --threads 4 --shuffle-buffer 8388608 --ft-clip 0.498039 --checkpoint /dev/null --hidden 256 --epochs 1"
R="--rel full --rel-width 128 --rel-clip 127 --pawn-pairs near --pair-cols 16 --hot files --hot-side right --ap 32 --ap-flat"
NET=nets/base+ap32+sh+k5+flat+s8-s2-h256-100.e1.bin
score() { $T train $D $S --epoch-size 6000000 --lr 0 --lr-end 0 --seed 11 --init $1 --out nets/tmp-score.bin --ap-score $2 $R $3 > nets/score.log 2>&1 || { tail -2 nets/score.log; exit 1; }; rm -f nets/tmp-score.bin nets/tmp-score.bin.rel nets/tmp-score.e1.bin nets/tmp-score.e1.bin.rel; }
tune() { $T train $D $S --epoch-size 20000000 --lr 2e-4 --lr-end 1e-5 --seed 12 --init $1 --out $2.bin --ap-ridge 100000 $R --ap-list $3 > $2.log 2>&1 || { tail -2 $2.log; exit 1; }; }
pick() { python3 choose.py $1 turnover.bin $2 $3 $4 $5; }
[ -s lists/dense.score ] || score $NET lists/dense.score ""
pick lists/dense.score flat lists/one-$B.ids $B price
pick lists/dense.score flat lists/p4-$B.ids $(python3 -c "print(4*$B)") price; tune $NET nets/p4-$B lists/p4-$B.ids
score nets/p4-$B.e1.bin lists/p4-$B.score "--ap-list lists/p4-$B.ids"; pick lists/p4-$B.score lists/p4-$B.ids lists/p2-$B.ids $(python3 -c "print(2*$B)") price
python3 sub.py nets/p4-$B.e1.bin lists/p4-$B.ids lists/p2-$B.ids nets/p4to2; tune nets/p4to2.bin nets/p2-$B lists/p2-$B.ids
score nets/p2-$B.e1.bin lists/p2-$B.score "--ap-list lists/p2-$B.ids"; pick lists/p2-$B.score lists/p2-$B.ids lists/steps-$B.ids $B price
