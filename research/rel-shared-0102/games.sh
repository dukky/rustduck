#!/bin/bash
# commit-check: no training: two engine builds and checks for 4,000 games at 100,000 nodes, minutes
# games.sh ARM COMMIT: pairs-s2 and ARM each in the engine of pawn-pairs-engine-0102 at COMMIT, as OpenBench builds it (make EVALFILE=). games.txt: name, commit, sha256, its first 8, bench.
set -e; cd ~/agent-runs/rel-shared; W=$PWD; a=$1; bash agree.sh run/$a/net.bin $2; export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2; N="nice -n 19 taskset -c 6,7"; mkdir -p games
for n in pairs-s2 $a; do net=$W/run/$n/net.bin; [ $n = $a ] || net=$HOME/agent-runs/pawn-pairs/run/pairs-s2/net.bin
  [ "$(cat $net $net.rel | sha256sum | cut -c1-64)" = "$(cat $(dirname $net)/done.txt)" ] || { echo "FAILED: $n is not the net its run wrote"; exit 1; }
  python3 -I eng/join.py $W/eng/src $net games/$n.bin; (cd eng/src; $N make EVALFILE=$W/games/$n.bin EXE=$W/games/rd-$n > $W/games/make.log 2>&1; git checkout -q -f -- .)
  s=$(sha256sum games/$n.bin | cut -c1-64); echo "$n $2 $s ${s:0:8} $($N games/rd-$n bench 2>/dev/null | sed -n 's/^Nodes searched *: *//p')" | tee -a games/games.txt; done
# the scores' scale: one version is played, as it is; beyond 2% the coordinator decides
$N python3 eng/src/scripts/net_scale.py $W/trainer-pp.sh run/$a/net.bin ~/agent-runs/pawn-pairs/run/pairs-s2/net.bin games/factor ~/rustduck-data/val-g19.bin; echo "FACTOR $(cat games/factor)"; echo GAMES_READY
