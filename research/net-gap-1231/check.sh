#!/bin/bash
# The detour must change nothing: our own net behind the pipe, a foreign engine asked but not used, and a level of zero, against the plain engine.
cd ~/netgap; T=$(mktemp -d)
s() { printf 'setoption name Hash value 64\nposition fen r1bq1rk1/pp2b1pp/n1pp1n2/3P1p2/2P1p3/2N1P2N/PP2BPPP/R1BQ1RK1 b - - 2 10\ngo nodes 25000\nposition fen 8/5k2/1pnrp1p1/p1p4p/P6P/4R1PK/1P3P2/4R3 b - - 1 38\ngo nodes 25000\nbench 8\nquit\n' | timeout 300 eng/$1 | grep -E 'depth|bestmove|searched' | sed -E 's/(nps|time|hashfull) [0-9]+//g'; }
s plain > $T/plain; wc -l < $T/plain; s rd > $T/off
own="RD_EXT_EVAL=$PWD/eng/rd RD_EXT_MUL=1 RD_EXT_KEY=eval RD_EXT_END=eval"
export RD_EXT_EVAL=$PWD/eng/rd RD_EXT_MUL=1 RD_EXT_KEY=eval RD_EXT_END=eval
s rd > $T/own; RD_EXT_MODE=level s rd > $T/level; RD_EXT_MODE=rank s rd > $T/rank; RD_EXT_MODE=in:half s rd > $T/half
export RD_EXT_EVAL=$PWD/eng/triumviratus-9.0 RD_EXT_MUL=0.4681 RD_EXT_KEY="NNUE evaluation" RD_EXT_END="NNUE evaluation"
RD_EXT_MODE=nil s rd > $T/nil; for c in open mid end queens level uneven close decided tactical; do RD_EXT_MODE=in:$c s rd | tail -1; done; s rd | tail -1; RD_EXT_MODE=level s rd | tail -1; RD_EXT_MODE=rank s rd | tail -1
for x in off own level rank half nil; do cmp $T/plain $T/$x && echo "$x: same"; done
