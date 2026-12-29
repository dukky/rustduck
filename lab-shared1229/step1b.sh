# step 1 went slower than planned: judge the arms that decide first, the 4096-node slices later
cd ~/shared1229; PY=venv/bin/python; P=pos2a.txt; M="nodes 1000000"
while ! grep -q "c/real_a" step1a.log; do sleep 2; done
pkill -f "step1.sh a"; pkill -f "solve.py"; pkill -x main-bin; sleep 1
HASH=65 $PY solve.py $P c/onehash65_a main-bin 1 "$M"
$PY judge.py $P jc_a.txt 5000000 c/one_a c/slice256_a c/real_a c/onehash65_a
$PY an.py $P jc_a.txt c/one_a c/*_a
$PY an.py $P jc_a.txt c/real_a c/*_a
echo STEP1DONE
