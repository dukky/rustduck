#!/bin/bash
cd ~/netmean/mean; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_BUILD_JOBS=2 RUSTDUCK_MIX_NET=$HOME/netmean/nets/rel512c.bin
nice -n 19 cargo test --release -q --target-dir ../t-test second:: -- --include-ignored --test-threads 1 --nocapture 2>&1 | tail -20
nice -n 19 cargo test --release -q --target-dir ../t-test -- --test-threads 2 2>&1 | tail -15
echo TESTED
