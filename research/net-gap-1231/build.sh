#!/bin/bash
# The unpatched engine and the study build from the same source.
cd ~/netgap/src || exit 1
export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
if [ ! -s ../eng/plain ]; then nice cargo build --release -q -j 2 || exit 1; cp target/release/rustduck ../eng/plain; fi
rm -rf ../patched; mkdir ../patched; cp -r Cargo.* src net scripts ../patched/; python3 -I ../patch_engine.py ../patched || exit 1
cd ../patched && CARGO_TARGET_DIR=../target-p nice cargo build --release -q -j 2 && cp ../target-p/release/rustduck ../eng/.rd && mv ../eng/.rd ../eng/rd  # games under way keep the file they opened
