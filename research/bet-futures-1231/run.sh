#!/bin/bash
# run.sh: the whole measuring run, inside window.sh; every step can be started again
cd ~/futures; say() { echo "$(date -u +%FT%TZ) $*" >> run.log; }; PY="ve/bin/python"
four() { for i in 0 1 2 3; do "$@" & done; wait; }
join() { for e in rec x fen; do for c in $(seq 0 $3); do [ -e parts/$1$c.done ] && cat parts/$1$c.$e; done > $2.$e; done; }
until [ "$(systemctl is-active ob-worker)" != active ]; do sleep 2; done; sleep 8
say main; four bash gen.sh main 1 0 34; join main M 34
say judge; for i in 0 1 2 3; do $PY judge.py M $i 4 40000 2>> run.log & done; wait
say learn; four bash gen.sh learn 1 0 47; join learn L 47; $PY keep.py L M >> run.log 2>&1
say readouts; bash jobs.sh fin f:ev:1:0:1 f:evshuf:1:0:1 f:score:1:0:0 b:ev:1:0:1
K=$($PY -c "import numpy; print(float(numpy.load('L.keep.npz')['K']))"); say "test 1, K $K"; $PY choose.py M $K fin > test1.txt 2>&1
say weights; J=(); for a in events shuffled present; do for w in 0.03 0.1 0.3 1 3; do J+=(t:$a:4:0:$w); done; for w in 0.1 0.3 1; do J+=(f:$a:4:0:$w); done; done; for w in 0.3 1 3; do J+=(t:plbits:4:0:$w); done; bash jobs.sh sel "${J[@]}"
$PY pick.py sel > weights.txt; w() { awk -v k=$1 '$1 == k {print $2}' weights.txt; }
say teach; J=(); for s in 0 1 2; do for n in 1 4 16; do J+=(t:score:$n:$s:0); for a in events shuffled present; do J+=(t:$a:$n:$s:$(w t:$a)); done; done; J+=(t:plscore:1:$s:0 t:plbits:1:$s:$(w t:plbits)); done
for s in 0 1; do for n in 1 4; do J+=(f:score:$n:$s:0); for a in events shuffled present; do J+=(f:$a:$n:$s:$(w f:$a)); done; done; done
bash jobs.sh fin "${J[@]}"
say read; $PY teach.py M $K fin t > test2.txt 2>&1; $PY teach.py M $K fin f > test2f.txt 2>&1; say finished
