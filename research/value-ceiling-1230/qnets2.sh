#!/bin/bash
# qnets.sh: static and quiescence values of our older nets at the frozen tree nodes (m2.fen of the study)
cd ~/valceil; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; N=$HOME/obworker/src/Client/Networks; V=$HOME/valceil/nets; mkdir -p qn; F=$HOME/netgain/m2.fen
[ -d nw ] || { git clone -q $HOME/netgain/two nw; git -C nw remote set-url origin https://github.com/dukky/rustduck.git; }
while read sha pairs; do set -- $pairs; f1=${1##*=}; [ "$f1" = - ] || { [ -s $N/$f1 ] && f1=$N/$f1 || f1=$V/$f1; }
  (cd nw && (git cat-file -e $sha 2>/dev/null || git fetch -q origin $sha); git checkout -q -f $sha && python3 ../qpatch.py . && { [ "$f1" = - ] || cp $f1 net/nnue.bin; } && nice -n 15 cargo build --release -q -j2 2>&1 | grep -A5 ^error; [ -f target/release/rustduck ] && mv target/release/rustduck ../qbin)
  for p in $pairs; do n=${p%%=*}; f=${p##*=}; [ $f = - ] || { [ -s $N/$f ] && f=$N/$f || f=$V/$f; [ -s $f ] || { echo no $n; continue; }; }
    (echo "setoption name Hash value 1"; [ $f = - ] || echo "setoption name EvalFile value $f"; echo "qevalf $F"; echo quit) | nice -n 15 ./qbin 2>&1 | grep "^V\|ile error" | sed 's/^V //' > qn/$n; echo $n $(wc -l < qn/$n); done
done <<X
54b8bd2b82dd6ef03ec084f932ff65ba5670ca76 a-s2=C4C4D101
2a42fce1b5649497fc64185caf3878a487e13b99 ctl-s1=8C39BA5D ctl-s2=22B789D2
cf60a81748ca04b35cf3c4e8ed2c9095dcc5bc69 l5-s1=732027D2
a7d2be115bf54e65d5f9280245e8df9e6b4d1423 q4-s1=DF498296
X
echo QNETSDONE
