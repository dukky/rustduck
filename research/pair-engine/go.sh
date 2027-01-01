#!/bin/bash
# go.sh HOST BIN ROUNDS IDX LISTS [NAMES]: runs (the worker must be off: hold.sh) and prints
S=/private/tmp/claude-501/s/808620566713/scratchpad; rm -f $S/pe/$1/$2-*.tsv
(cd $S/pe; COPYFILE_DISABLE=1 tar czf - run.sh g15.txt *.ids | ~/rustduck-data/vssh $1 'cd ~/pe; tar xzmf - 2>/dev/null')
~/rustduck-data/vssh $1 "cd ~/pe; [ -e HOLD ] || { echo 'worker not held'; exit 1; }; rm -f $2-*.tsv; G=${G:-g60.txt} bash run.sh $2 $2 ${N:-30000} $3 ${P:-1} $4 $5" || exit 1
bash $S/pe/get.sh $1 "$2-*.tsv"; python3 $S/pair-engine/scripts/diag/pairbench.py -n "$6" $S/pe/$1/$2-*.tsv
