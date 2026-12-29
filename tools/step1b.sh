cd ~/rules1228; while ! grep -q DONE corr1.txt; do sleep 3; done
S=3600
for s in 1 2; do python3 gp2.py g2ev.log RuleNode RfpOff=1 evolve $s $S & python3 gp2.py g2ra.log RuleNode RfpOff=1 random 10$s $S & done; wait
python3 pick2.py RfpOff=1 RuleNode 6 g2ev.log g2ra.log > pick2.txt; echo PICKED >> pick2.txt
