#!/bin/bash
# Our own 1/10-scale nets with other shares of data or other labels (built for net-gain-1229) on the judged positions, one process.
cd ~/netgap; N=$HOME/obworker/src/Client/Networks; B=$HOME/netgain/nets-bin
while read -r sha pairs; do for p in $pairs; do n=${p%%=*}; f=$N/${p##*=}; [ -s "$f" ] || { echo "no $n"; continue; }
  for s in lc0 games; do [ -s st/$s/own-$n ] || (echo "setoption name EvalFile value $f"; echo "evalf $PWD/pos/$s.fen"; echo quit) | nice -n 15 $B/$sha 2>&1 | grep "^V" | sed 's/^V //' > st/$s/own-$n; echo "$n $s $(wc -l < st/$s/own-$n) $(head -1 st/$s/own-$n)"; done; done
done <<X
54b8bd2b82dd6ef03ec084f932ff65ba5670ca76 a-s1=E83380EB a-s2=C4C4D101 own-25=89E112CD own-60=FD2D6895 lc0-2023=4F704707 no-old=36D19C46 newer=5099BC7D leela-labels=45802ED4 net-alone=3D7CCC1B net-alone-s2=970B9FC7 mix-s1=5A6D9082
0cd24728177635b035c02a0038ed804dae0009e1 rel512c=EF76AE29 rel256c=B894306A wide=BCF4E71C
X
