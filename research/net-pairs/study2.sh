#!/bin/bash
# study2.sh, inside wrap.sh: the repaired search (docs/net-pairs-2027-01-01.md, 6d); no training
cd ~/netpairs/study; T=../nnue-trainer8; B="--net main.bin --king-buckets kb64-a --rel full --rel-width 512 --rel-clip 127 --head pairwise-skip --fit fit.bin --val ../data/val-g13.bin --val ../data/val-g19.bin --threads 4"
say() { echo "$(date -u +%T) $*" >> study2.log; }
say start; gcc -O2 -o onegame ../src8/research/net-pairs/onegame.c || { say FAILED gcc; exit 1; }
[ -s all.bin ] || { : > all.bin; for f in unread/*.rfp; do $T unpack $f raw.bin > unpack.log 2>&1 && ./onegame < raw.bin >> all.bin 2>> study2.log || { say "FAILED $f"; exit 1; }; rm raw.bin; done; }
# 3 million of them, half from each month (the file is in their order)
n=$(($(stat -c %s all.bin) / 32)); { head -c 48000000 all.bin; tail -c 48000000 all.bin; } > fit.bin
say "fit.bin $(($(stat -c %s fit.bin) / 32)) games"
timeout 9000 $T fit-groups $B --pair-labels front.bin:front.names --pair-labels kinds.bin:kinds.names > fit2A.txt 2> fit2A.err; say "fit2A $?"
# The test, on the half of the games that ranks; then the ten best and the pawn pairs ONCE on the other half, and with another position's facts.
L=$(grep -P '^[^\t]+\t-?[0-9.]+\t' fit2A.txt | sort -t$'\t' -k2,2 -gr | head -10 | cut -f1); L=$(printf '%s\npawn pairs near\n' "$L" | sort -u | paste -sd';'); say "confirm: $L"
timeout 3600 $T fit-groups $B --pair-labels front.bin:front.names --pair-labels kinds.bin:kinds.names --confirm "$L" > fit2C.txt 2> fit2C.err; say "fit2C $?"
timeout 3600 $T fit-groups $B --pair-labels front.bin:front.names --pair-labels kinds.bin:kinds.names --only "$L" shuffled > fit2S.txt 2> fit2S.err; say "fit2S $?"
say STUDY2_OVER
