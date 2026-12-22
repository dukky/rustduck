#!/bin/bash
# head-batch.sh LABEL ROUNDS NAME...: build the named heads (table below), replay one tree through each, time them, delete the builds.
set -u
S=$HOME/agent-runs/head-cost; cd $S/src; L=$1 R=$2; shift 2
declare -A V=( [same]="|--h1 32" [h16]="SHAPE_H1=16|--h1 16" [h24]="SHAPE_H1=24|--h1 24" [m16]="SHAPE_H2=16|--h2 16" [h16m16]="SHAPE_H1=16 SHAPE_H2=16|--h1 16 --h2 16"
 [nolin]="SHAPE_SKIP=1|--h1 32" [nohead]="SHAPE_HEAD=0|--h1 0" [acc8]="SHAPE_ACC=8|--h1 32" [split2]="SHAPE_SPLIT=2|--h1 32" [split4]="SHAPE_SPLIT=4|--h1 32"
 [fma]="SHAPE_FMA=1|--h1 32" [split4fma]="SHAPE_SPLIT=4 SHAPE_FMA=1|--h1 32" [exact]="SHAPE_SPLIT=4 SHAPE_ACC=8|--h1 32" )
args=()
for n in same "$@"; do
  case $n in b[0-9]*) ;; *) [ -x $S/out/$n/v3 ] || ~/agent-runs/cpu.sh tools/shape/build.sh $n "${V[$n]%%|*}" "${V[$n]##*|}" || exit 1;; esac
  case $n in same) ;; b[0-9]*) [ -s $S/$n.bin ] || python3 tools/shape/mknet.py net/nnue.bin src/nnue_layout.rs $S/$n.bin --bias -${n#b}
    args+=("$n=$S/out/same:EvalFile=$S/$n.bin");; *) args+=("$n=$S/out/$n"); echo "$n $(printf "bench\nevalhash\nquit\n" | ~/agent-runs/cpu.sh $S/out/$n/native | grep -E "Nodes searched|eval hash" | tr "\n" " ")";; esac
done
export TAPE_FENS=$PWD/tools/shape/gamefens.txt TAPE_DEPTH=${DEPTH:-13} TAPE=$S/g${DEPTH:-13}
[ -s $TAPE ] || printf "bench $TAPE_DEPTH\nquit\n" | TAPE_MODE=rec ~/agent-runs/cpu.sh $S/out/same/v3 | grep Nodes
TAPE_MODE=replay python3 tools/shape/ab2.py run --main $S/out/same "${args[@]}" --rounds $R --depth $TAPE_DEPTH --json $S/$L.json > $S/$L.txt 2>&1
cat $S/$L.txt; for n in "$@"; do rm -rf $S/out/$n $S/$n.bin; done; echo "BATCH_DONE $L"; du -sm $S | cut -f1
