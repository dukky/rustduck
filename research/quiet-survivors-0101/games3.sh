#!/bin/bash
# more games for the margins, other openings (seed 13); ends by 17:50 UTC, the worker stays off
cd ~/surv0101; while pgrep -f "^/bin/bash ./games2.sh" > /dev/null; do sleep 2; done
export END="2027-01-01 17:50" BIN=survg
for s in 13 14; do for m in 30 15 0; do ./play.sh G$m-$s 500 $s 25000 "SurvKeep=1 SurvGate=$m" 25000 ""; done; done; echo GAMES3 DONE
