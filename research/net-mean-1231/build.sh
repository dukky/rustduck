#!/bin/bash
# build.sh: main, the engine with the mean, and the same with main's shape for the second net (control); two threads, nice 19
set -e; cd ~/netmean; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_BUILD_JOBS=2
b() { (cd $1; nice -n 19 cargo build --release -q --target-dir ../t-$2 $3 $4 2>&1 | grep -A9 ^error || true); cp t-$2/release/rustduck bin/$2; }
b main main; b mean mean; b mean control --features second-as-main
sha256sum bin/*; echo BUILT
