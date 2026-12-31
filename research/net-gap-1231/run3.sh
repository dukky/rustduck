#!/bin/bash
# Where the Elo is: their value in one class of positions at a time, 10,000 nodes, rounds of 100 openings an arm. ${1:-triumviratus-9.0}; second word: first opening
cd ~/netgap; e=triumviratus-9.0
for s in ${1:-1 101 201 301}; do for m in level rank in:open in:mid in:end in:tactical not:tactical in:half in:pawns12 in:blocked; do bash game.sh $e+$m 10000 100 $s; done; done
