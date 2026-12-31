#!/bin/bash
# The night: data, circuits, then games (5 threads) beside the offline tests (3 threads); fixed nodes throughout, so sharing the processor is harmless.
cd ~/bb; say() { echo "$(date -u +%T) $*" >> master.log; }
say "speeds"; [ -e speed.log ] || ./speed > speed.log
say data; ./night1.sh; say circuits; ./night3.sh
th() { sed -n "s/^threshold \(-*[0-9]*\) loses $2% .*/\1/p" "fit-$1.log" | head -1; }
qu() { sed -n "s/^quantile $2: //p" "fit-$1.log" | head -1; }
head -2 o32-0.txt > o0.txt
[ -s arms.txt ] || cat > arms.txt <<E
sum-all|bitord=o0.txt|500
o32-cut|bitord=o32-0.txt bitcut=1|500
o32-all|bitord=o32-0.txt|500
o12-cut|bitord=o12-0.txt bitcut=1|500
price5-cut|bitord=o32-0.5.txt bitcut=1|500
price1-all|bitord=o32-1.txt|500
shuf-cut|bitord=oshuf-0.txt bitcut=1|500
lmr|bitord=o32-0.txt bitcut=1 bitlmr=300|500
cap1|bitcap=cap.txt bitskip=$(th cap 1)|500
cap2|bitcap=cap.txt bitskip=$(th cap 2)|500
turn-more|bitturn=turn.txt bithi=$(qu turn 0.95)|500
turn-both|bitturn=turn.txt bithi=$(qu turn 0.95) bitlo=$(th turn 1)|500
err-rfp|bitval=err.txt bitrfp=100|500
err-qs|bitval=err.txt bitqs=100|500
E
say games; ./runarms.sh arms.txt 25000 5 25 & g=$!
sed 's/LAB_T=8/LAB_T=3/' night2.sh > night2b.sh; chmod +x night2b.sh
./night2b.sh blow turn cutsafe qcap filter resid pawns null draw late eval quiet order policy
PARTS=soft ; export PARTS; sed 's/n-\$t/soft-$t/' night2b.sh > night2c.sh; chmod +x night2c.sh; ./night2c.sh order
say offline done; wait $g; say games done
