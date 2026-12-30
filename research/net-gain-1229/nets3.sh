#!/bin/bash
# nets3.sh: the rest of our nets with a fixed-node match and a file on this server
cd ~/netgain; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; N=$HOME/obworker/src/Client/Networks
while read sha pairs; do set -- $pairs; f1=$N/${1##*=}
  [ -x nets-bin/$sha ] || (cd nw && (git cat-file -e $sha 2>/dev/null || git fetch -q origin $sha); git checkout -q -f $sha && python3 ../rankpatch.py . && cp $f1 net/nnue.bin && nice -n 15 cargo build --release -q -j2 2>&1 | grep -A5 ^error; [ -f target/release/rustduck ] && cp target/release/rustduck ../nets-bin/$sha; rm -f target/release/rustduck)
  for p in $pairs; do n=${p%%=*}; f=$N/${p##*=}; [ -s $f ] || { echo no $n; continue; }; for s in nodefens qfens; do
    [ -s nets-out/$n.$s ] || (echo "setoption name EvalFile value $f"; echo "evalf $s.txt"; echo quit) | nice -n 15 ./nets-bin/$sha 2>&1 | grep "^V\|ile error" | sed 's/^V //' > nets-out/$n.$s; echo $n $s $(wc -l < nets-out/$n.$s); done; done
done <<X
54b8bd2b82dd6ef03ec084f932ff65ba5670ca76 a-s2=C4C4D101 mix-s1=5A6D9082 mix-s2=65CC0E53 lc0-2023=4F704707 own-25=89E112CD own-60=FD2D6895 no-old=36D19C46 newer=5099BC7D leela-labels=45802ED4 finish-s1=240EFE22 finish-s3=ED58C21D hard-s1=B3509C86 hard-s3=AD2E52AF
0cd24728177635b035c02a0038ed804dae0009e1 rel256c=B894306A rel512c=EF76AE29
2a42fce1b5649497fc64185caf3878a487e13b99 ctl-s2=22B789D2
cf60a81748ca04b35cf3c4e8ed2c9095dcc5bc69 l5-s1=732027D2
a7d2be115bf54e65d5f9280245e8df9e6b4d1423 q4-s1=DF498296
ad32c961cbe5d46be8615ad9252f831424cfa1b1 h16-s1=225F9B32
ccac58816eb8b91cd76d2d5e069de034371eb5ac h1024-rel512c=B30DE8C0
113532e576142f1eb6c114f42f6d323fdd55e848 v10=6C19A060
49a10da7535390d1556925c84a38a3a99c84997e W4=CB8743E4 W6=160C21CF
842b477edb06f25a42428137c906c977d3c4b4fb arm5=F651841D arm10=CE145528
X
echo NETS3DONE
