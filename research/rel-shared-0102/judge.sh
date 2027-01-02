#!/bin/bash
# commit-check: no training: two nets on held-out positions, about 15 minutes on two cores
# judge.sh relsh-s2: the arm against pairs-s2: loss on V = val-g13 and val-g19 at each net's best scale, then by how often training saw a position's rarest relation.
# judge.sh short: the small nets of short.sh against each other.
cd ~/agent-runs/rel-shared || exit 1; D=~/rustduck-data; N="nice -n 19 taskset -c 6,7"; mkdir -p blocks
ev() { local n=$1 net=$2; shift 2; for k in 13 19; do [ -s blocks/$n.$k ] || $N bin/np-trainer eval --net $net --val $D/val-g$k.bin --buckets 8 --head pairwise-skip --lambda 0.5 --best-scale --blocks blocks/$n.$k --threads 2 --rel full --pawn-pairs near "$@" | grep "best scale" | sed "s/^/$n g$k /"; done; }
if [ "$1" = short ]; then s=${2:-1}; K="--king-buckets kb8m --rel-width 128"
  # the other trainer keeps the relations in a file of its own, one byte a weight
  python3 -I - $s <<'P'
import array, sys
p = f'short/np-s{sys.argv[1]}.bin'; a = array.array('b', open(f'{p[:-4]}.e1.bin.ap', 'rb').read()); r = array.array('h', open(p + '.rel', 'rb').read()); n = 75040 * 128; assert len(a) == n and not any(r[:n])
open(p + '.rel.new', 'wb').write(array.array('h', a).tobytes() + r[n:].tobytes())
P
  ln -sf np-s$s.bin short/npf-s$s.bin; mv short/np-s$s.bin.rel.new short/npf-s$s.bin.rel
  for x in old npf me cardold cardme; do ev $x-s$s short/$x-s$s.bin $K; done
  for p in "old npf" "old me" "cardold cardme" "npf me" "old cardold" "me cardme"; do set -- $p; (cd blocks; python3 -I ../judge.py $1-s$s $2-s$s); done; echo JUDGE_END; exit
fi
a=$1; K="--king-buckets kb64-a --rel-width 512"; C=~/agent-runs/pawn-pairs/run/pairs-s2/net.bin; [ -s run/$a/done.txt ] || { echo "$a is not done"; exit 1; }
ev pairs-s2 $C $K; ev $a run/$a/net.bin $K; (cd blocks; python3 -I ../judge.py pairs-s2 $a)
$N bin/nnue-trainer rel-rare --net $C --net run/$a/net.bin $(sed -E 's/^(--data [^ ]+).*/\1/' ~/agent-runs/net-data/arms/control) --total 6831000000 --per 200000 --val $D/val-g13.bin --val $D/val-g19.bin --threads 2 --head pairwise-skip --rel full --rel-width 512 --pawn-pairs near
echo JUDGE_END
