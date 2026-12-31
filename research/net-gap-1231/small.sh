#!/bin/bash
# Today's shape at 1/10 of the training (the control of the through-blocker inputs, 8EF85CC0) in today's engine, and both small nets of that pair as evaluators.
cd ~/netgap; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; N=$HOME/obworker/src/Client/Networks
b() { (cd $1 && cp $2 net/nnue.bin && : > net/rel.bin && CARGO_TARGET_DIR=../tgt-$1 nice cargo build --release -q -j1 2>&1 | grep -A5 "^error"; cp ../tgt-$1/release/rustduck ../eng/$3); rm -rf tgt-$1; }
rm -rf s-ctl s-xr; mkdir s-ctl; cp -r src/{Cargo.toml,Cargo.lock,src,net,scripts} s-ctl/; b s-ctl $N/8EF85CC0 ctl-s1
[ -d xr.git ] || git clone -q --filter=blob:none --no-checkout -b xray-inputs-1230 https://github.com/dukky/rustduck xr.git; git -C xr.git checkout -q 7c335f98 -- Cargo.toml Cargo.lock src net/head_fixture.txt scripts; mkdir s-xr; cp -r xr.git/{Cargo.toml,Cargo.lock,src,net,scripts} s-xr/; python3 -I light.py s-xr light
cp $N/8EF85CC0 /tmp/ng-ctl; b s-xr $N/8EF85CC0 rd-ctl; b s-xr $N/7684F6C7 rd-xray
for e in ctl-s1; do printf 'bench\nquit\n' | eng/$e | tail -1; done
for s in lc0 games; do for e in rd-ctl rd-xray; do rm -f st/$s/$e; K=1 nice python3 static.py pos/$s.fen st/$s $e; done; done; rm -rf s-ctl s-xr; echo SMALL_DONE
