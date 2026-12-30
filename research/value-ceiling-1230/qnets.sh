#!/bin/bash
# qnets.sh: static and quiescence values of our older nets at the frozen tree nodes (m2.fen of the study)
cd ~/valceil; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; N=$HOME/obworker/src/Client/Networks; V=$HOME/netgain/val; mkdir -p qn; F=$HOME/netgain/m2.fen
[ -d nw ] || { git clone -q $HOME/netgain/two nw; git -C nw remote set-url origin https://github.com/dukky/rustduck.git; }
while read sha pairs; do set -- $pairs; f1=${1##*=}; [ "$f1" = - ] || { [ -s $N/$f1 ] && f1=$N/$f1 || f1=$V/$f1; }
  (cd nw && (git cat-file -e $sha 2>/dev/null || git fetch -q origin $sha); git checkout -q -f $sha && python3 ../qpatch.py . && { [ "$f1" = - ] || cp $f1 net/nnue.bin; } && nice -n 15 cargo build --release -q -j2 2>&1 | grep -A5 ^error; [ -f target/release/rustduck ] && mv target/release/rustduck ../qbin)
  for p in $pairs; do n=${p%%=*}; f=${p##*=}; [ $f = - ] || { [ -s $N/$f ] && f=$N/$f || f=$V/$f; [ -s $f ] || { echo no $n; continue; }; }
    (echo "setoption name Hash value 1"; [ $f = - ] || echo "setoption name EvalFile value $f"; echo "qevalf $F"; echo quit) | nice -n 15 ./qbin 2>&1 | grep "^V\|ile error" | sed 's/^V //' > qn/$n; echo $n $(wc -l < qn/$n); done
done <<X
2bfc4f3d new=-
6294d947 old=-
54b8bd2b82dd6ef03ec084f932ff65ba5670ca76 a-s1=E83380EB captures-s1=45D79473 a-s2=C4C4D101 mix-s1=5A6D9082 mix-s2=65CC0E53 lc0-2023=4F704707 own-25=89E112CD own-60=FD2D6895 no-old=36D19C46 newer=5099BC7D leela-labels=45802ED4 finish-s1=240EFE22 finish-s3=ED58C21D hard-s1=B3509C86 hard-s3=AD2E52AF net-alone-s2=970B9FC7 net-alone=3D7CCC1B
0cd24728177635b035c02a0038ed804dae0009e1 wide=BCF4E71C rel512=429B3E9E rel256=E647204D rel256c=B894306A rel512c=EF76AE29
2a42fce1b5649497fc64185caf3878a487e13b99 outscale=- ctl-s1=8C39BA5D experts=2441F8E1 expcont=B779B477 ctl-s2=22B789D2
113532e576142f1eb6c114f42f6d323fdd55e848 h1536=C4BD903F v10=6C19A060
df9c69fa07d2de2728c5af2646d212b3d947490f h1024=731F4B51
$(cat $HOME/netgain/kbsha) kb64a=38571A7D
cf60a81748ca04b35cf3c4e8ed2c9095dcc5bc69 l5-s1=732027D2
a7d2be115bf54e65d5f9280245e8df9e6b4d1423 q4-s1=DF498296
ad32c961cbe5d46be8615ad9252f831424cfa1b1 h16-s1=225F9B32 h16-s2=3C43FE9D
ccac58816eb8b91cd76d2d5e069de034371eb5ac h1024-rel512c=B30DE8C0
66ac9b6c9570bd27da133eb9886b4ac80ca4d505 skip-s1=1BCE723A
49a10da7535390d1556925c84a38a3a99c84997e W4=CB8743E4 W6=160C21CF
842b477edb06f25a42428137c906c977d3c4b4fb arm5=F651841D arm10=CE145528
X
echo QNETSDONE
