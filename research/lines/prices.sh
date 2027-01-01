#!/bin/bash
# prices.sh ROUNDS, inside wrap.sh: builds and times all forms, first with the embedded net, then with relation rows of zeros (so that engines without the sliding attacks search the same tree)
cd ~/lines/src || exit 1; export CARGO_TARGET_DIR=$HOME/lines/tgt; R=$1
bash research/lines/build.sh base l1:1:64 l2:2:64 l12:1:128 l16:1:384
ZERO=1 bash research/lines/build.sh z zd:::1 zd1:1:64:1 zd12:1:128:1 zd16:1:384:1
cp research/lines/bin/z research/lines/bin/z2
cd research/lines; python3 price.py $R 2 base base2 l2 l1 l12 l16; python3 price.py $R 2 z z2 zd zd1 zd12 zd16
