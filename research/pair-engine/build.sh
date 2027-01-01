#!/bin/bash
# build.sh NAME: builds ~/pe/src into ~/pe/bin-NAME (measuring, with symbols)
cd ~/pe/src; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" PAIR_MEASURE=1 CARGO_PROFILE_RELEASE_STRIP=false CARGO_PROFILE_RELEASE_DEBUG=line-tables-only
rm -f target/release/rustduck; nice -n 19 cargo build --release -j4 2>&1 | grep -E "^error" -A8
cp target/release/rustduck ~/pe/bin-$1 && echo built
