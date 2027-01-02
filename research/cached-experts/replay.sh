#!/bin/bash
set -eu
work=$PWD/tmp/parts
here=$PWD/research/cached-experts
mkdir -p "$work/ap/net"
git archive 5eb6d942 src Cargo.toml Cargo.lock | tar -x -C "$work/ap"
python3 "$here/build.py" "$work/ap"
cp "$here/components.rs" "$work/ap/"
ln -sf "$(realpath "$1")" "$work/ap/net/nnue.bin"
touch "$work/ap/net/rel.bin"
tsv=$(realpath "$2")
cd "$work/ap"
cargo build --offline --release -j1
target/release/rustduck < "$tsv" >../scores
