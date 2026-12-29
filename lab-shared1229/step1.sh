cd ~/shared1229; PY=venv/bin/python; mkdir -p c
N=$(($(wc -l < pos2.txt)/2)); L=$(sed -n ${N}p pos2.txt | cut -d';' -f1)
awk -F';' -v l=$L '$1<=l' pos2.txt > pos2a.txt; awk -F';' -v l=$L '$1>l' pos2.txt > pos2b.txt
h=$1; P=pos2$h.txt; M="nodes 1000000"
$PY solve.py $P c/one_$h main-bin 1 "$M"
PIN=1 PAR=8 $PY solve.py $P c/slice256_$h main-bin 8 "$M" SliceNodes=256
$PY solve.py $P c/real_$h main-bin 8 "$M"
PIN=1 PAR=8 $PY solve.py $P c/slice4096_$h main-bin 8 "$M" SliceNodes=4096
HASH=65 $PY solve.py $P c/onehash65_$h main-bin 1 "$M"
$PY judge.py $P jc_$h.txt 5000000 c/*_$h
$PY an.py $P jc_$h.txt c/one_$h c/*_$h
$PY an.py $P jc_$h.txt c/real_$h c/*_$h
echo STEP1DONE
