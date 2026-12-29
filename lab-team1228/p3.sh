cd ~/team1228; PY=venv/bin/python; M="movetime 110"
while ! grep -q GDONE p2.log; do sleep 2; done
$PY treestat.py pos1.txt 40 1000000 "TeamDefer=0;TeamSkip=1;TeamDefer=3;TeamDefer=3,TeamSkip=1;TeamDefer=3,TeamSkip=1,TeamMode=5;TeamStop=3;TeamRoot=1;TeamRoot=2" > tree.txt
echo TREEDONE
mkdir -p f
a() { n=$1; shift; $PY solve.py pos1.txt f/$n lab-bin 8 "$M" "$@"; }
a today
a defer TeamDefer=3
a defer_same TeamDefer=3 TeamSkip=1
a defer_first TeamDefer=3 TeamSkip=1 TeamMode=5
a stop TeamStop=3
a today2
a reduce TeamDefer=3 TeamMode=2
a root_rotate TeamRoot=1
a root_refute TeamRoot=2
a vote TeamVote=1
a random TeamDefer=3 TeamSkip=1 TeamRand=16
$PY judge.py pos1.txt j1.txt 5000000 r/t*0 f/*
$PY an.py pos1.txt j1.txt f/today f/*
$PY an.py pos1.txt j1.txt f/today2 f/*
echo P3DONE
