#!/bin/bash
# logs, fit, the scale of nodes, controls, exact arms
cd ~/limit0101
[ -s prior.txt ] || { rm -f dec.?; echo "logs $(date -u +%T)"; python3 log.py 0 2400 25000 12; ls -la dec.?; ~/agents/al-signal-data/venv/bin/python fit.py > fit.txt 2>&1; tail -70 fit.txt; echo "fit $(date -u +%T)"; }
ALL="LtKinds=639 LtSkipDepth=8"
for x in 7000 10000 14000 20000 40000; do ./play.sh scale-$x 500 1 $x "" 5000 ""; done
./play.sh exact-b1 200 2 5000 "$ALL" 5000 ""
./play.sh zero-1 200 2 5000 "$ALL LtAcc=0" 5000 ""
./play.sh shuf2-1 150 2 5000 "$ALL LtAcc=200 LtShuffle=1" 5000 ""
echo STAGE1 DONE
