cd ~/netgain; . venv/bin/activate
until grep -q ^QTRUTH step3.log; do sleep 30; done
rm -f arms/oldseed.* arms/newseed.*
BIN=./two-j nice -n 5 python arms.py pos.txt arms 100000 oldjit1:000000::1 oldjit2:000000::2 newjit1:111111::1 newjit2:111111::2; echo JITARMS $(date)
for k in 0 1 2 3; do nice -n 5 python judge.py pos.txt arms judged $k 4 & done; wait; echo JITJUDGED $(date)
python moves.py pos.txt arms judged > moves2.txt; echo MOVES2
