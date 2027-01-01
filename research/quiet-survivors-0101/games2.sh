#!/bin/bash
# gated form, all nodes counted, 25,000 nodes, development openings (seed 11 as before); ends by 17:50 UTC, the worker stays off
cd ~/surv0101; while pgrep -f "^/bin/bash ./games1.sh" > /dev/null; do sleep 2; done
export END="2027-01-01 17:50" BIN=survg
p(){ ./play.sh "$1" $2 11 25000 "$3" 25000 ""; }
p G30 500 "SurvKeep=1 SurvGate=30"; p G15 500 "SurvKeep=1 SurvGate=15"; p G0 500 "SurvKeep=1 SurvGate=0"; p G15d2 600 "SurvKeep=1 SurvGate=15 SurvKeepDepth=2"; echo GAMES2 DONE
