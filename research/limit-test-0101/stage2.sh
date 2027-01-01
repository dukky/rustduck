#!/bin/bash
# choice of strength, first set of openings (seed 2), 300 games each
cd ~/limit0101; A="LtKinds=639"
MILD="LtSkipDepth=8 LtSlope=25 LtCap=2 LtSkip=600 LtSkipQ=600"; MID="LtSkipDepth=8"; STR="LtSkipDepth=8 LtSlope=100 LtCap=4 LtSkip=300 LtSkipQ=300"
p(){ ./play.sh "$1" 150 2 5000 "$2" 5000 ""; }
p t18-mid "$A LtAcc=180 $MID"; p t18-mild "$A LtAcc=180 $MILD"; p t18-str "$A LtAcc=180 $STR"
p hind-1 "LtKinds=1023 LtSkipDepth=99 LtCap=6"; p exact-str "$A LtSkipDepth=99 LtCap=6"; p exact-d0-1 "$A $MID LtDeep=0"
p t30-mid "$A LtAcc=300 $MID"; p t30-str "$A LtAcc=300 $STR"; p t10-mild "$A LtAcc=100 $MILD"; p t10-mid "$A LtAcc=100 $MID"
echo STAGE2 DONE
