#!/bin/bash
# ungated K from depth 2 on, 25,000 nodes, all counted, fresh openings (seed 21); ends 03:45 UTC
cd ~/keep0102; cp ~/fastchess . 2>/dev/null; nice -5 ~/so/ve/bin/python long2.py > long2.txt 2>&1 &
cd ~/keep0102; export END="2027-01-02 03:45" BIN=gl; ./play.sh Kd2 1500 21 25000 "SurvKeep=1 SurvKeepDepth=2" 25000 ""; echo KD2 DONE
