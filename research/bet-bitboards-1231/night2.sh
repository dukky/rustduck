#!/bin/bash
# night2.sh TASK... : first tests on all the data, eight threads, one task after the other
cd ~/bb; F=$(ls log/n*.bin | paste -sd,); P=$(ls log/p*.bin | paste -sd,)
for t in "$@"; do
  f=$F; m=99999999; [ $t = policy ] && f=$P; [ $t = draw ] && f=games2.txt
  LAB_T=8 ./lab $t $f $m ${PARTS:-ceil,circ,fam,shuf,plant} > n-$t.log 2>&1
done
