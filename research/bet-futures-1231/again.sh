#!/bin/bash
# again.sh: test 2 once more: weights chosen at each size, a planted world the net can hold, a wider net
cd ~/futures; say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }; PY="ve/bin/python"
say pairs; J=(); for n in 16 4 1; do for s in 0 1 2; do J+=(t:ppscore:$n:$s:0); for a in ppbits ppshuf; do for w in 0.3 1; do J+=(t:$a:$n:$s:$w); done; done; done; done; bash jobs.sh fin "${J[@]}"
say "weights at full size"; J=(); for s in 0 1 2; do for a in events shuffled present; do for w in 0.1 0.3 1; do J+=(t:$a:1:$s:$w); done; done; done; bash jobs.sh fin "${J[@]}"
$PY teach.py M 192.0 fin t > test2b.txt 2>&1
say wide; J=(); for s in 0 1; do J+=(w:score:1:$s:0); for a in events shuffled present; do for w in 0.3 1; do J+=(w:$a:1:$s:$w); done; done; done; bash jobs.sh fin "${J[@]}"
$PY teach.py M 192.0 fin w > test2w.txt 2>&1; say "again finished"
