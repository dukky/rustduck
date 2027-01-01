#!/bin/bash
# free probes, 25,000 nodes, development openings (seed 11); ends by 17:55 UTC
cd ~/surv0101; export END="2027-01-01 17:55" BIN=surv; F="SurvFree=1"
p(){ ./play.sh "$1" $2 11 25000 "$3" 25000 ""; }
p K 400 "$F SurvKeep=1"; p S-K 300 "$F SurvKeep=1 SurvSign=1 SurvMargin=47"; p RK 400 "$F SurvKeep=1 SurvBack1024=1024"
p R 300 "$F SurvBack1024=1024"; p W 300 "$F SurvRefuted1024=1336"
# the limit test's open question: skipping alone at 25,000 nodes, with its scale
export BIN=lt; ./play.sh lt-scale-35000 200 12 35000 "" 25000 ""; ./play.sh lt-scale-50000 200 12 50000 "" 25000 ""
./play.sh lt-skip18 120 12 25000 "LtKinds=516 LtAcc=180 LtSkipDepth=8 LtSlope=100 LtCap=4 LtSkip=300 LtSkipQ=300" 25000 ""
export BIN=surv; p T-K 300 "$F SurvKeep=1 SurvSign=2"; p K-b 1000 "$F SurvKeep=8 SurvBack1024=1024 SurvRefuted1024=1336"
echo GAMES1 DONE
