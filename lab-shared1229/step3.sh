# step3.sh SET : equal time, 8 threads: today, the shared tree, today again, today with 1.3 times the time; and the same at 500 ms on a third of the positions
cd ~/shared1229; PY=venv/bin/python; q=$1; P=pos$q.txt; mkdir -p e; B=${2:-tree-bin}
[ -f $P ] || $PY mkpos.py 2 1400 $P
split -n l/4 -d $P e/pos_${q}_
for k in 0 1 2 3; do
  a() { n=$1; l=$2; shift 2; $PY solve.py e/pos_${q}_0$k e/${n}_${q}_$k $B 8 "$l" "$@"; }
  a today "movetime 110"
  a tree "movetime 110" SharedTree=1
  a today2 "movetime 110"
  a more "movetime 143"
done
for n in today tree today2 more; do cat e/${n}_${q}_[0-3] > e/$n.$q; done
$PY judge.py $P jc_$q.txt 5000000 e/*.$q
$PY an.py $P jc_$q.txt e/today.$q e/*.$q
echo STEP3DONE
