#!/bin/bash
# The coordinator's cut of 1 January 13:35 UTC: one kind at a time at the plausible accuracy, strong use; planted waste; 25,000 nodes. Ends at 16:50 UTC.
cd ~/limit0101; export END="2027-01-01 16:50"; S="LtAcc=180 LtSkipDepth=8 LtSlope=100 LtCap=4 LtSkip=300 LtSkipQ=300"
p(){ ./play.sh "$1" $2 2 ${4:-5000} "$3" ${5:-5000} ""; }
p waste-plain 250 "LtKinds=0 LtWaste=30"
p one-reduce 110 "LtKinds=2 $S"; p one-order 110 "LtKinds=1 $S"; p one-first 110 "LtKinds=256 $S"; p one-prune 110 "LtKinds=516 $S"; p one-qs 110 "LtKinds=32 $S"
p waste-reduce 110 "LtKinds=2 $S LtWaste=30"
p scale25-50000 100 "" 50000 25000; p all18-25k 50 "LtKinds=639 $S" 25000 25000
p one-research 100 "LtKinds=64 $S"; p one-root 100 "LtKinds=128 $S"; p one-null 100 "LtKinds=8 $S"; p one-singular 100 "LtKinds=16 $S"
p all-first18 100 "LtKinds=895 $S"
echo STAGE3 DONE
