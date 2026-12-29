cd ~/netgain; . venv/bin/activate
while [ ! -s g1.log ]; do sleep 20; done
python positions.py 3000 pos.txt games/allnew-1.pgn
A="old:000000 new:111111"; for i in 0 1 2 3 4 5; do z=000000; o=111111; A="$A alone$i:${z:0:$i}1${z:$((i+1))} drop$i:${o:0:$i}0${o:$((i+1))}"; done
A="$A oldseed:000000::7 newseed:111111::7 stranger:111111:Stranger=1 oldnocorr:000000:CorrMode=1 newnocorr:111111:CorrMode=1 a0cross:100000:CorrMode=2"
echo $A > arms.txt; python arms.py pos.txt arms 100000 $A; echo ARMSDONE $(date)
for k in 0 1 2 3; do python judge.py pos.txt arms judged $k 4 & done; wait; echo JUDGED $(date)
