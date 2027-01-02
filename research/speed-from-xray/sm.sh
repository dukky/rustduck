# sm.sh SECS OUT NAME...: two processors, all in turn
cd ~/sfx; t=$1; o=$2; shift 2; l=(); for n in "$@"; do l+=("$n=v/$n"); done
for c in 1 3; do python3 mq2.py --cpu $c --max $t --json $o-$c.json g60.txt "${l[@]}" > $o-$c.out 2>&1 & done; wait; free -m | sed -n 2p; python3 mq2.py --report $1 $o-1.json $o-3.json | tee $o.res
