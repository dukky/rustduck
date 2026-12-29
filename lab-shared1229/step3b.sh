# 500 ms on all of set 2a (the first 1300 are done), and one thread at the node counts that matter:
# as many nodes as today's 8 threads get (their ceiling), and as many as the tree's nodes are worth by its overhead at equal depth (1.42 at 110 ms, 1.35 at 500 ms)
cd ~/shared1229; PY=venv/bin/python; P=pos2a.txt
tail -n +1301 $P > e/rest_2a.txt; split -n l/4 -d e/rest_2a.txt e/rpos_
a() { n=$1; f=$2; l=$3; shift 3; $PY solve.py $f e/$n tree-bin 8 "$l" "$@"; }
for k in 0 1 2 3; do a Rtoday.$k e/rpos_0$k "movetime 500"; a Rtree.$k e/rpos_0$k "movetime 500" SharedTree=1; done
echo ARMSDONE
for n in today tree; do cat e/L$n.2a.[0-2] e/R$n.[0-3] > e/A$n; done
$PY solve.py $P e/one5050 main-bin 1 "nodes 5050000"; $PY solve.py $P e/one2650 main-bin 1 "nodes 2650000"
$PY solve.py $P e/one465 main-bin 1 "nodes 465000"; $PY solve.py $P e/one1130 main-bin 1 "nodes 1130000"
$PY judge.py $P js_2a.txt 5000000 e/S*.2a e/one465 e/one1130; $PY an.py $P js_2a.txt e/Stoday.2a e/S*.2a e/one465 e/one1130
$PY judge.py $P jl_2a.txt 15000000 e/Atoday e/Atree e/one5050 e/one2650; $PY an.py $P jl_2a.txt e/Atoday e/Atree e/one5050 e/one2650; $PY an.py $P jl_2a.txt e/one2650 e/Atree
echo STEP3BDONE
