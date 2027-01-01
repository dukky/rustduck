#!/bin/bash
# count.sh ROUNDS NAME...: instructions, cycles and mispredicted branches of the searches of price.py (program start taken off), least of the rounds
cd "$(dirname "$0")"; P=$HOME/agent-runs/speed/perf; [ -n "$C" ] && PIN="taskset -c $C"
(echo "setoption name Hash value 16"; while read f; do printf 'ucinewgame\nposition fen %s\ngo nodes 30000\n' "$f"; done < g60.txt; echo quit) > in.txt; echo quit > q.txt
for r in $(seq $1); do for e in "${@:2}"; do for f in q in; do echo "$e $f $($PIN $P stat -x, -e instructions:u,cycles:u,branch-misses:u bin/$e < $f.txt 2>&1 >/dev/null | cut -d, -f1 | tr '\n' ' ')"; done; done; done | awk '{k=$1" "$2; for(i=3;i<6;i++) if(!((k,i) in m)||$i<m[k,i]) m[k,i]=$i; if(!($1 in s)){s[$1]=1;o[++n]=$1}} END {for(j=1;j<=n;j++){e=o[j]; printf "%-8s",e; for(i=3;i<6;i++){v=m[e" in",i]-m[e" q",i]; if(j==1)b[i]=v; printf "  %.4g (%+.2f%%)",v,100*v/b[i]-100}; print ""}}'
