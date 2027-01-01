#!/bin/bash
# two processes, 220 positions each, 25,000 nodes, gate 15 in play
run(){ { printf 'setoption name Hash value 16\nsetoption name SurvKeep value 1\nsetoption name SurvGate value 15\n'; awk -F';' -v w=$1 'NR>6500 && NR%8==w{print "ucinewgame\nposition fen "$5"\ngo nodes 25000"}' ../pos10k.txt; echo quit; } | RUSTDUCK_GLOG=gl.$1 nice -10 ./gl > /dev/null; }
run 0 & run 4 & wait; run 2 & run 6 & wait; wc -l gl.?
