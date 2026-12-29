cd ~/team1228; PY=venv/bin/python; mkdir -p r
$PY mkpos.py 0 800 pos1.txt; wc -l pos1.txt
for n in 1000000 500000 250000 125000; do $PY solve.py pos1.txt r/t1_$n main-bin 1 "nodes $n"; done
$PY solve.py pos1.txt r/t8_1000000 main-bin 8 "nodes 1000000"
$PY solve.py pos1.txt r/t4_1000000 main-bin 4 "nodes 1000000"
$PY solve.py pos1.txt r/t2_1000000 main-bin 2 "nodes 1000000"
$PY solve.py pos1.txt r/t8b_1000000 main-bin 8 "nodes 1000000"
$PY solve.py pos1.txt r/t1_2000000 main-bin 1 "nodes 2000000"
$PY judge.py pos1.txt j1.txt 5000000 r/t*0
$PY an.py pos1.txt j1.txt r/t1_1000000 r/t*0
echo P1DONE
