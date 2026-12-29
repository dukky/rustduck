# shared learning: the older laboratory build of 25 Dec against itself (0 = nothing shared, 56 = history tables, 57 = and eval cache)
cd ~/team1228; PY=venv/bin/python; cp ~/smp/bin/lab old-bin
while ! grep -q P3DONE p3.log; do sleep 5; done
for s in 0 56 57; do $PY solve.py pos1.txt f/old_share$s old-bin 8 "movetime 110" SmpShare=$s; done
$PY judge.py pos1.txt j1.txt 5000000 f/*
$PY an.py pos1.txt j1.txt f/old_share0 f/old*
echo P4DONE
