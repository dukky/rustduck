#!/bin/bash
# merge.sh: every net projected onto coarser layouts, loss on three held-out sets, at its own best scale. Results merge.tsv.
cd ~/buckets; R="--rel full --rel-width 512 --rel-clip 127"
go() { # net, trainer, head, layout it has, switches
  local n=$1 t=bin/$2 h=$3 from=$4; shift 4
  ev() { for v in val-g13 val-g19 val-t80-mar; do echo -e "$n\t$1\t$v\t$($t eval --net $2 --val data/$v.bin --buckets 8 --king-buckets $3 --head $h --lambda 0.5 --best-scale --threads 6 "${@:4}" 2>/dev/null | tail -1)" | tee -a merge.tsv; done; }
  ev own nets/$n.bin $from "$@"
  for l in m1x b5 k16 c32; do
    [ $from = kb16m ] && [ $l != m1x ] && continue
    $t remap --net nets/$n.bin --from $from --king-buckets file:lay/$l --buckets 8 --head $h --data data/H.bin --out tmp.bin "$@" > remap-$n-$l.log 2>&1 || { echo "FAILED $n $l $(tail -1 remap-$n-$l.log)"; continue; }
    ev $l tmp.bin file:lay/$l "$@"
  done
}
go full t16 pairwise-skip kb64-a $R; go old-full t16 pairwise-skip kb64-a
go rel10 t32 pairwise kb64-a $R; go old10 t32 pairwise kb64-a
go ctl t16 pairwise-skip kb64-a $R; go pairs t16 pairwise-skip kb64-a $R --pawn-pairs near
go s4-30 t32 pairwise kb16m-s4; go e4-30 t32 pairwise kb16m-e4; go kb32m-30 t32 pairwise kb32m
