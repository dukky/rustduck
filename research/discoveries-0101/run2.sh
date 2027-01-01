#!/bin/bash
# run2.sh [GAMES_PER_PART]: second test. Fresh roots, arms2 on the selected ones, judges; four cores. Needs $DISC_DIR/{rd2,judge.py,judges}.
D=${DISC_DIR:?}; G=${1:-250}
mkdir -p "$D/two" && cd "$D/two" || exit 1
ps=()
for p in 0 1 2 3; do
  ( echo "disc games 20270103 $((p * G)) $((p * G + G)) 3000 100000 g$p.txt" | nice -n 10 ../rd2 > g$p.log 2>&1 &&
    echo "disc arms2 g$p.txt a$p.txt 0 1 0 0" | nice -n 10 ../rd2 > a$p.log 2>&1 ) & ps+=($!)
done
for p in "${ps[@]}"; do wait "$p" || { echo "a part failed"; exit 1; }; done
[ -n "$JUDGE_SKIP" ] && exit 0
JUDGE_DIR="$D/two" JUDGE_N=4 nice -n 10 python3 ../judge.py rise 'A|B|T|zero|[SR]\d?(key|key25|key300|d4|d8|head|label)' > j.log 2>&1 || exit 1
