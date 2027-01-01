#!/bin/bash
# god.sh BIN ROUNDS IDX LISTS NAMES [env]: on the desktop, two cores through the slot script
S=/private/tmp/claude-501/s/808620566713/scratchpad; mkdir -p $S/pe/desktop; rm -f $S/pe/desktop/$1-*.tsv
(cd $S/pe; tar czf - *.ids | ssh -o BatchMode=yes $DESKTOP 'cd ~/agent-runs/pair-engine; tar xzmf - 2>/dev/null')
~/rustduck-data/dssh "cd ~/agent-runs/pair-engine; rm -f $1-*.tsv; export $6 RUSTDUCK_PAIR_LISTS=$4; printf 'pairbench 30000 $2 g60.txt $3\nquit\n' > god.in; for i in 1 2; do (RUSTDUCK_PAIR_OUT=$1-\$i.tsv bash ~/agent-runs/speed/slot.sh ./bin-$1 < god.in > /dev/null 2>&1) & done; wait; tar czf - $1-*.tsv" | tar xzf - -C $S/pe/desktop
python3 $S/pair-engine/scripts/diag/pairbench.py -n "$5" $S/pe/desktop/$1-*.tsv
