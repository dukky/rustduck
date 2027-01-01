#!/bin/bash
# ipp.sh binary "options" : instructions and cycles a node over 60 positions of 300,000 nodes
T=$(mktemp); { echo "setoption name Hash value 64"; printf "$2"; while read -r p; do echo ucinewgame; echo "position fen $p"; echo "go nodes 300000"; done < pos60.txt; echo quit; } > $T
/usr/bin/time -l $1 < $T 2>&1 | awk '/^info nodes/{n+=$3} /instructions retired/{i=$1} /cycles elapsed/{c=$1} END{printf "%d nodes %.0f instr %.0f cycles\n",n,i/n,c/n}'; rm $T
