#!/bin/bash
# build.sh OUTDIR: `zero` (relation rows all zero, UCI `relsplit 0..6` leaves steps out) and `none` (no relations): one search tree for all. From the repository root.
set -e
O=$1; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
trap 'git checkout -q net' EXIT
python3 -c '
import struct,zlib
n,r=open("net/nnue.bin","rb").read(),open("net/rel.bin","rb").read(); z=bytes(len(r)-16)
open("net/nnue.bin","wb").write(n+r[:12]+struct.pack("<I",zlib.adler32(z,zlib.adler32(n)))+z); open("net/rel.bin","wb")'
cargo build --release 2>&1 | grep -E "^error|Finished"; cp target/release/rustduck $O/zero
git show HEAD:net/nnue.bin > net/nnue.bin; cargo build --release 2>&1 | grep -E "^error|Finished"; cp target/release/rustduck $O/none
for o in 0 1 2 3 4 5 6; do printf "relsplit $o\nbench\nquit\n" | $O/zero | grep -E "searched"; done; printf "bench\nquit\n" | $O/none | grep -E "searched|SIMD"; echo BUILT
