#!/bin/bash
# head-cost.sh count|time [rounds]: cost per node of cheaper final layers on one fixed tree (tools/shape/cost.patch, evals from a tape).
# count: instructions only, four rounds, any load. time: cycles, needs a quiet window (OpenBench worker and trainers off).
set -eu
W=$HOME/agent-runs/net-heads; S=$W/cost; export PATH=$HOME/.cargo/bin:$PATH
cd $S; git apply --check tools/shape/cost.patch 2>/dev/null && git apply tools/shape/cost.patch
declare -A V=( [same]="|--h1 32" [h16]="SHAPE_H1=16|--h1 16" [h16f2]="SHAPE_H1=16 SHAPE_FLIGHT=2|--h1 16" [skip]="SHAPE_SKIP=1|--h1 32"
 [h16skip]="SHAPE_H1=16 SHAPE_SKIP=1|--h1 16" [nol1]="SHAPE_NOL1=1|--h1 32" [nohead]="SHAPE_HEAD=0|--h1 0" )
L="h16 h16f2 skip h16skip nol1 nohead"; [ "$1" = time ] && L="h16 skip nohead"
for n in same $L; do [ -x $W/out/$n/v3 ] || ~/agent-runs/cpu.sh tools/shape/build.sh $n "${V[$n]%%|*}" "${V[$n]##*|}"; done
export TAPE_FENS=$S/tools/shape/gamefens.txt TAPE_DEPTH=13 TAPE=$W/g13
[ -s $TAPE ] || printf "bench 13\nquit\n" | TAPE_MODE=rec ~/agent-runs/cpu.sh $W/out/same/v3 | grep Nodes
a=(); for n in $L; do a+=("$n=$W/out/$n"); done
[ "$1" = time ] && R=${2:-32} || R=4
TAPE_MODE=replay python3 tools/shape/ab2.py run --main $W/out/same "${a[@]}" --rounds $R --depth 13 --json $W/cost-$1.json | tee $W/cost-$1.txt
