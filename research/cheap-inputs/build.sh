#!/bin/bash
# build.sh: the engines to be priced, into ~/cheap/bin
cd ~/cheap/src || exit 1; mkdir -p ../bin; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_TARGET_DIR=$HOME/cheap/target-eng
one() { HOT_SETS=$2 HOT_FORM=$3 nice cargo build --release -j"${J:-4}" > ../build.log 2>&1 && cp $CARGO_TARGET_DIR/release/rustduck ../bin/$1 && echo built $1; }
nice cargo build --release -j"${J:-4}" > ../build.log 2>&1 && cp $CARGO_TARGET_DIR/release/rustduck ../bin/base && echo built base
for a in ${A:-files-M:1:1 files-L:1:2 files-S:1:3 files-F:1:4 king-L:2:2 mob-L:4:2 loose-L:8:2 ctrl-L:16:2 bundle-L:31:2 all-F:31:4 all-S:15:3}; do IFS=: read n s f <<< $a; one $n $s $f; done
cp ../bin/base ../bin/base2
