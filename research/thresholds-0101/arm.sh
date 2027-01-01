#!/bin/bash
# arm.sh NAME DATA SIZE ORDWEIGHT ARGS...: one fine-tuning run, its outputs on hh.bin and on the outside-judged samples, its loss on val-g19 (judging only); keeps only the outputs
n=$1 d=$2 s=$3 w=$4; shift 4
./tr.sh $n.bin $s ${SEED:-1} --data $d --data ord --data-weight $w "$@" > $n.log 2>&1 || { tail -3 $n.log; exit 1; }
rm -f $n.ckpt $n.e1.bin $n.e1.bin.rel; H=hh ./ev.sh $n; ./oj.sh $n
echo "$n $(./val.sh $n)"; [ -n "$KEEP" ] || rm -f $n.bin $n.bin.rel
