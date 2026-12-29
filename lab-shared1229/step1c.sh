# after the first verdict: two one-thread searches that differ by chance (evaluation +-1 centipawn)
cd ~/shared1229; PY=venv/bin/python
while ! grep -q STEP1DONE step1b.log; do sleep 5; done
for s in 1 2; do RUSTDUCK_ENOISE=$s $PY solve.py pos2a.txt c/noise${s}_a zob-bin 1 "nodes 1000000"; done
$PY judge.py pos2a.txt jc_a.txt 5000000 c/one_a c/slice256_a c/real_a c/noise1_a c/noise2_a
for b in one noise1 real; do $PY an.py pos2a.txt jc_a.txt c/${b}_a c/one_a c/noise1_a c/noise2_a c/slice256_a c/real_a; done
echo STEP1CDONE
