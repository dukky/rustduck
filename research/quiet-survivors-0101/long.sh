#!/bin/bash
# logs of 420 fresh positions at three lengths, 4 processes; then the analysis
cd ~/keep0102; rm -f b25.* b100.* b300.*
run(){ { printf 'setoption name Hash value 64\nsetoption name SurvKeep value 1\nsetoption name SurvGate value 0\n'; awk -F';' -v w=$1 'NR>200 && NR<=2950 && NR%26==w{print "ucinewgame\nposition fen "$5"\ngo nodes '$2'000"}' pos.txt; echo quit; } | RUSTDUCK_GLOG=b$2.$1 RUSTDUCK_GRATE=$3 ./gl > /dev/null; }
for s in "25 16" "100 64" "300 192"; do set -- $s; run 0 $1 $2 & run 6 $1 $2 & run 13 $1 $2 & run 19 $1 $2 & wait; wc -l b$1.* | tail -1; date -u +%T; done
ls venv/bin/python >/dev/null 2>&1 || { python3 -m venv venv && venv/bin/pip -q install numpy scikit-learn; }
venv/bin/python long.py > long.txt 2>&1; echo LONG DONE
