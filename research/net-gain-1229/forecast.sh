#!/bin/bash
# forecast.sh NAME SHA: static values of the net embedded in commit SHA (of our repository) for forecast.py; run in a clone's research/net-gain-1229 on a server. val.fen and val.lab beside it if at hand.
set -e; cd "$(dirname "$0")"; H=$PWD; export PATH=$HOME/.cargo/bin:$PATH; python3 m2.py fens m2.fen; python3 forecast.py fens m0.fen
W=$(mktemp -d); git worktree add -q --detach $W $2; (cd $W && python3 $H/rankpatch.py . && RUSTFLAGS="-C target-cpu=native" cargo build --release -q)
for s in m2 m0 val; do [ -s $s.fen ] || continue; (echo "evalf $s.fen"; echo quit) | $W/target/release/rustduck | grep ^V | sed 's/^V //' > $1.$s; done
git worktree remove --force $W; wc -l $1.*
