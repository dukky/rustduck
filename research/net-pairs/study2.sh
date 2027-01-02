#!/bin/bash
# study2.sh, inside wrap.sh: the repaired search (docs/net-pairs-2027-01-01.md, 6d); no training
cd ~/netpairs/study; T=../nnue-trainer8; B="--net main.bin --king-buckets kb64-a --rel full --rel-width 512 --rel-clip 127 --head pairwise-skip --fit fit.bin --val ../data/val-g13.bin --val ../data/val-g19.bin --threads 4"
say() { echo "$(date -u +%T) $*" >> study2.log; }
say start; gcc -O2 -o onegame ../src8/research/net-pairs/onegame.c || { say FAILED gcc; exit 1; }
: > fit.bin; for f in unread/*.rfp; do $T unpack $f raw.bin > unpack.log 2>&1 && ./onegame < raw.bin >> fit.bin 2>> study2.log || { say "FAILED $f"; exit 1; }; rm raw.bin; done; say "fit.bin $(($(stat -c %s fit.bin) / 32)) games"
timeout 9000 $T fit-groups $B --pair-labels front.bin:front.names --pair-labels kinds.bin:kinds.names > fit2A.txt 2> fit2A.err; say "fit2A $?"
say STUDY2_OVER
