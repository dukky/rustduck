#!/bin/bash
# cut.sh WIDTH: once the arm pairs4+files-R of this width is in results.tsv, ends the arms.py that made it (its next arm was dropped) and the trainer it started
cd ~/cheap
until grep -qP "^pairs4\+files-R\t1\t$1\t" results.tsv; do sleep 5; done
P=$(pgrep -f "^python3 arms.py 1 $1 1 100 base files-M pairs" | head -1); [ -n "$P" ] || exit 1
C=$(pgrep -P "$P"); kill "$P"; [ -n "$C" ] && kill $C
echo "$(date -u +%T) cut $P $C" >> jobs.log
