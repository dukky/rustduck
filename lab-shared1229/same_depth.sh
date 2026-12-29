# does the shared tree at depth d choose as well as one thread at depth d? (the split code with one thread searches the same tree exactly)
cd ~/shared1229; PY=venv/bin/python; P=pos2a.txt
$PY solve.py $P c/d15one_a solo-bin 1 "depth 15"
$PY solve.py $P c/d15tree_a solo-bin 8 "depth 15" SharedTree=1
$PY solve.py $P c/d15two_a solo-bin 2 "depth 15" SharedTree=1
RUSTDUCK_ENOISE=1 $PY solve.py $P c/d15noise_a zob-bin 1 "depth 15"
while ! grep -q STEP1CDONE step1c.log; do sleep 5; done
$PY judge.py $P jc_a.txt 5000000 c/d15*_a
$PY an.py $P jc_a.txt c/d15one_a c/d15*_a
echo DEPTHDONE
