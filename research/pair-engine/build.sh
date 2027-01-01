#!/bin/bash
# build.sh NAME: builds ~/pe/src into ~/pe/bin-NAME (measuring), and -count
cd ~/pe/src; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" PAIR_MEASURE=1
rm -f target/release/rustduck; nice -n 19 cargo build --release -j2 2>&1 | grep -E "^error" -A8
cp target/release/rustduck ~/pe/bin-$1
[ -n "$2" ] && PAIR_COUNT=1 nice -n 19 cargo build --release -j2 2>&1 | grep -E "^error" -A8 && true; [ -n "$2" ] && cp target/release/rustduck ~/pe/bin-$1-count
echo built
