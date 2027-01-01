#!/bin/bash
# go.sh HOST BIN ROUNDS IDX LISTS [NAMES]: runs and prints
S=/private/tmp/claude-501/s/808620566713/scratchpad; rm -f $S/pe/$1/$2-*.tsv
(cd $S/pe; tar czf - run.sh *.ids | ~/rustduck-data/vssh $1 'cd ~/pe; tar xzmf - 2>/dev/null')
~/rustduck-data/vssh $1 "cd ~/pe; rm -f $2-*.tsv; bash quiet.sh run.sh $2 $2 30000 $3 1 $4 $5"
bash $S/pe/get.sh $1 "$2-*.tsv"; python3 $S/pair-engine/scripts/diag/pairbench.py -n "$6" $S/pe/$1/$2-*.tsv
