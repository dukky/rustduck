cd ~/team1228; PY=venv/bin/python; mkdir -p s; M="movetime 110"
$PY mkpos.py 1 2700 pos2.txt; wc -l pos2.txt; split -n l/5 -d pos2.txt s/pos_
for q in 0 1 2 3 4; do
  a() { n=$1; b=$2; t=$3; l=$4; shift 4; $PY solve.py s/pos_0$q s/${n}_$q $b $t "$l" "$@"; }
  a today lab-bin 8 "$M"
  a vote lab-bin 8 "$M" TeamVote=1
  a votestop lab-bin 8 "$M" TeamVote=1 TeamStop=3
  a random lab-bin 8 "$M" TeamDefer=3 TeamSkip=1 TeamRand=16
  a one lab-bin 1 "nodes 1500000"
done
for n in today vote votestop random one; do cat s/${n}_[0-4] > s2_$n; done
$PY judge.py pos2.txt j2.txt 5000000 s2_*
$PY an.py pos2.txt j2.txt s2_today s2_*
echo P5DONE
