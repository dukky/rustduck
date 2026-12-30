cd ~/netgain; . venv/bin/activate
until grep -q ^JUDGED step2.log; do sleep 20; done
for k in 0 1 2 3; do python nodes.py pos.txt nodes 12000 $k 4 & done; wait; echo NODES $(wc -l nodes-*.txt | tail -n 1) $(date)
cat nodes-old-?.txt nodes-new-?.txt | cut -d' ' -f14- | sort -u > nodefens.txt; wc -l nodefens.txt
python quiet.py 10000 qfens.txt games/allnew-1.pgn
(nohup bash nets.sh > nets.log 2>&1 &)
for k in 0 1 2 3; do python truth.py nodefens.txt truth 50000 $k 4 & done; wait; echo TRUTH $(date)
for k in 0 1 2 3; do python truth.py qfens.txt qtruth 50000 $k 4 & done; wait; echo QTRUTH $(date)
bash rounds.sh
