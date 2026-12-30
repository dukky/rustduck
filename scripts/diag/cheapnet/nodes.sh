#!/bin/bash
# nodes.sh ENGINE POSFILE DEPTH opts... : nodes per position
E=$1 P=$2 D=$3; shift 3
{ echo "setoption name Hash value 64"; for o in "$@"; do echo "setoption name ${o%%=*} value ${o#*=}"; done
while read -r f; do echo ucinewgame; echo "position fen $f"; echo "go depth $D"; done < $P; echo quit; } | $E | awk '/^info depth/{for(i=1;i<=NF;i++){if($i=="nodes")n=$(i+1);if($i=="cp"||$i=="mate")c=$(i+1);if($i=="time")t=$(i+1)}} /^bestmove/{print n,$2,c,t}'
