#!/bin/bash
# push.sh: sources to the reserved server and a build there, one thread at nice 19
cd "$(dirname "$0")/../.." || exit 1
COPYFILE_DISABLE=1 tar --no-xattrs -czf - src Cargo.toml Cargo.lock | ~/rustduck-data/vssh plumstead 'tar xzf - -C ~/histsum/hs && cd ~/histsum/hs && export PATH=$HOME/.cargo/bin:$PATH && RUSTFLAGS="-C target-cpu=native" nice -n 19 cargo build --release -j 1 2>&1 | grep -E "^error|Finished|hsum" -A7 | head -80'
