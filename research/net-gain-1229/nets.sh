#!/bin/bash
# Static values of older nets at the sampled nodes and quiet positions. Our own commits, our own nets (from the OpenBench worker's folder).
cd ~/netgain; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; mkdir -p nets-bin nets-out; [ -d nw ] || git -C two worktree add -q --detach ../nw 2bfc4f3d
N=$HOME/obworker/src/Client/Networks
until [ -s qfens.txt ] && [ -s nodefens.txt ]; do sleep 20; done
while read sha pairs; do
  [ -x nets-bin/$sha ] || (cd nw && (git cat-file -e $sha 2>/dev/null || git fetch -q origin $sha); git checkout -q -f $sha && python3 ../rankpatch.py . && { [ $sha = 113532e576142f1eb6c114f42f6d323fdd55e848 ] && cp $N/C4BD903F net/nnue.bin; [ $sha = df9c69fa07d2de2728c5af2646d212b3d947490f ] && cp $N/731F4B51 net/nnue.bin; true; } && nice -n 15 cargo build --release -q -j2 2>&1 | grep -A5 ^error; [ target/release/rustduck -nt ../rankpatch.py ] && cp target/release/rustduck ../nets-bin/$sha; rm -f target/release/rustduck)
  for p in $pairs; do n=${p%%=*}; f=$N/${p##*=}; for s in nodefens qfens; do
    [ -s nets-out/$n.$s ] || (echo "setoption name EvalFile value $f"; echo "evalf $s.txt"; echo quit) | nice -n 15 ./nets-bin/$sha 2>&1 | grep "^V\|ile error" | sed 's/^V //' > nets-out/$n.$s; echo $n $s $(wc -l < nets-out/$n.$s); done; done
done <<X
54b8bd2b82dd6ef03ec084f932ff65ba5670ca76 a-s1=E83380EB
0cd24728177635b035c02a0038ed804dae0009e1 wide=BCF4E71C rel512=429B3E9E rel256=E647204D
2a42fce1b5649497fc64185caf3878a487e13b99 ctl-s1=8C39BA5D experts=2441F8E1 expcont=B779B477
113532e576142f1eb6c114f42f6d323fdd55e848 h1536=C4BD903F
df9c69fa07d2de2728c5af2646d212b3d947490f h1024=731F4B51
$(cat kbsha) kb64a=38571A7D
X
 NETSDONE
