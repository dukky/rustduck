# step3.sh SET SHORT LONG BIN "tree options": equal time, 8 threads: today, the shared tree, today again, today with 1.3 times the time.
# 110 ms on the first SHORT lines of positions of the set; 500 ms on its first LONG (today, tree, 1.3 times), judged at 15M nodes. Other work of mine is frozen while the clock matters.
cd ~/shared1229; PY=venv/bin/python; q=$1; P=pos$q.txt; mkdir -p e; B=${4:-tree-bin}; O=${5:-}
[ -f $P ] || $PY mkpos.py 2 2000 $P
hold() { while true; do pkill -STOP -x main-bin; pkill -STOP -x zob-bin; pkill -STOP -x log2-bin; sleep 0.5; done; }
hold & H=$!; trap 'kill $H; pkill -CONT -x main-bin; pkill -CONT -x zob-bin; pkill -CONT -x log2-bin' EXIT
head -$2 $P > e/short_$q.txt; head -$3 $P > e/long_$q.txt
split -n l/4 -d e/short_$q.txt e/pos_${q}_; split -n l/3 -d e/long_$q.txt e/lpos_${q}_
a() { n=$1; f=$2; l=$3; shift 3; $PY solve.py $f e/$n $B 8 "$l" "$@"; }
for k in 0 1 2 3; do f=e/pos_${q}_0$k
  a today.$q.$k $f "movetime 110"; a tree.$q.$k $f "movetime 110" SharedTree=1 $O; a today2.$q.$k $f "movetime 110"; a more.$q.$k $f "movetime 143"
done
for k in 0 1 2; do f=e/lpos_${q}_0$k
  a Ltoday.$q.$k $f "movetime 500"; a Ltree.$q.$k $f "movetime 500" SharedTree=1 $O; a Lmore.$q.$k $f "movetime 650"
done
kill $H; pkill -CONT -x main-bin; pkill -CONT -x zob-bin; pkill -CONT -x log2-bin; trap - EXIT
for n in today tree today2 more; do cat e/$n.$q.[0-3] > e/S$n.$q; done; for n in Ltoday Ltree Lmore; do cat e/$n.$q.[0-2] > e/F$n.$q; done
echo ARMSDONE
$PY judge.py e/long_$q.txt jl_$q.txt 15000000 e/FL*.$q; $PY an.py e/long_$q.txt jl_$q.txt e/FLtoday.$q e/FL*.$q
$PY judge.py e/short_$q.txt js_$q.txt 5000000 e/S*.$q; $PY an.py e/short_$q.txt js_$q.txt e/Stoday.$q e/S*.$q
echo STEP3DONE
