#!/bin/bash
# on the server: source in ~/limit0101/src, this folder's files in ~/limit0101
cd ~/limit0101; export PATH=$HOME/.cargo/bin:$PATH
( cd src && RUSTFLAGS="-C target-cpu=native" nice -19 cargo build -j2 --release 2>&1 | tail -1; cp target/release/rustduck ../plain; RUSTFLAGS="-C target-cpu=native" nice -19 cargo build -j2 --release --features limit 2>&1 | tail -1; cp target/release/rustduck ../lt )
for b in plain lt; do printf 'bench\nquit\n' | ./$b | tail -1; done
cp ~/rules1228/{fastchess,uho.epd} . ; cp ~/judge1229/pos.txt .; df -h / | tail -1
