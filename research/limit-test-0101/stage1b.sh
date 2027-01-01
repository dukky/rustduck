#!/bin/bash
# the fit, then controls and exact arms on the first set of openings
cd ~/limit0101; rm -f g/*.part
[ -s prior.txt ] || ~/agents/al-signal-data/venv/bin/python fit.py > fit.txt 2>&1; tail -3 fit.txt; [ -s prior.txt ] || exit 1
ALL="LtKinds=639 LtSkipDepth=8"
./play.sh exact-b1 150 2 5000 "$ALL" 5000 ""
./play.sh zero-1 200 2 5000 "$ALL LtAcc=0" 5000 ""
./play.sh shuf2-1 100 2 5000 "$ALL LtAcc=200 LtShuffle=1" 5000 ""
echo STAGE1b DONE
