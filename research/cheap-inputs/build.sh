#!/bin/bash
# build.sh: the engines to be priced, into ~/cheap/bin
cd ~/cheap/src || exit 1; mkdir -p ../bin; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/cheap/target-eng
one() { HOT_SETS=$2 HOT_FORM=$3 nice cargo build --release -j"${J:-4}" > ../build.log 2>&1 && cp $CARGO_TARGET_DIR/release/rustduck ../bin/$1 && echo built $1; }
nice cargo build --release -j"${J:-4}" > ../build.log 2>&1 && cp $CARGO_TARGET_DIR/release/rustduck ../bin/base && echo built base
one files-M 1 1; one files-L 1 2; one files-S 1 3; one files-F 1 4; one king-M 2 1; one king-L 2 2; one king-F 2 4; one mob-L 4 2; one loose-L 8 2; one ctrl-L 16 2; one bundle-L 31 2; one all-S 15 3
cp ../bin/base ../bin/base2
