#!/bin/bash
# session.sh [PARTS]: the whole session on an AVX2 server, about 85 min, by itself (run detached in the folder of the engines; log session.log).
# Stops the OpenBench worker and starts it again at the end, whatever happens. Needs n w (cut nets, knobs), rn rw (trained nets), mq.py, g60.txt, perf.
# One program a pinned core, three cores, other core idle; every part prints its own null (identical copy).
cd "$(dirname "$0")" || exit 1
L=session.log; exec >> $L 2>&1
trap 'sudo systemctl start ob-worker; echo "WORKER $(systemctl is-active ob-worker)"; echo "SESSION_END $(date -u +%T)"' EXIT
sudo systemctl stop ob-worker; sleep 5; echo "SESSION $(date -u +%T) load $(cut -d' ' -f1-3 /proc/loadavg)"; pgrep -x rustduck && echo "WARNING: an engine is running"
K="+RUSTDUCK_KNOBS"
part() { # part NAME SECONDS FLAGS -- ARMS...
  local name=$1 secs=$2; shift 2; echo "== $name $(date -u +%T)"
  for c in 0 1 2; do python3 mq.py --cpu $c --max $secs --json $name-$c.json "${F[@]}" g60.txt "$@" > $name-$c.out 2>&1 & done; wait
  grep -hE "DIFFERENT|Error|died" $name-?.out
  python3 mq.py "${F[@]}" --report $(echo $1 | cut -d= -f1) $name-?.json
}
for p in ${*:-width other real refresh rows near wide split}; do F=()
case $p in
width) part width 600 w=w null=w n=n;;                                                        # shipped 8-bit rows
other) part other 480 w16=w+opt:FtStore=i16 null=w+opt:FtStore=i16 n16=n+opt:FtStore=i16;;    # 16-bit rows, as the 1/10 nets play
real) F=(--free); part real 420 rw=rw null=rw rn=rn;;                                         # the trained nets, each its own tree
refresh) part refresh 480 n=n null=n a192=n$K=3:192:512:4 a384=n$K=3:384:512:4;;              # refresh of 768 in four walks, not six
rows) part rows 600 n=n null=n p256=n$K=0:256:256:4 p384=n$K=0:256:384:4 p768=n$K=0:256:768:4;; # bytes of a piece row requested ahead
near) part near 420 n=n null=n k2=n$K=0:256:512:2 k6=n$K=0:256:512:6;;                        # refreshes that leave the entry
wide) part wide 600 w=w null=w p256=w$K=0:256:256:4 p768=w$K=0:256:768:4 p1024=w$K=0:256:1024:4;;
when) part when 600 n2=n2 null=n2 late=n2$K=0:1:512:4 l2=n2$K=0:2:512:4 late768=n2$K=0:1:768:4;; # piece rows requested after the relations are numbered, or into the second cache
when1024) part when1024 600 w2=w2 null=w2 late=w2$K=0:1:512:4 l2=w2$K=0:2:512:4 late1024=w2$K=0:1:1024:4;;
split) echo "== split $(date -u +%T)"; { while read -r f; do printf 'ucinewgame\nposition fen %s\ngo nodes 60000\n' "$f"; done < g60.txt; echo quit; } > in
  for r in 1 2 3 4; do for e in w n; do
    sudo taskset -c 1 ./perf record -q -F 2000 -e cpu-clock:u -o split-$e-$r.data ./$e < in > /dev/null 2>&1
    sudo ./perf report -i split-$e-$r.data --no-children --stdio -q -n 2>/dev/null | grep -v '^$' | head -24 | sed "s/^/$e $r /"
  done; done;;
esac; done
