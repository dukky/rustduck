#!/bin/bash
# build.sh: every engine of the study, two jobs, nice 19
cd ~/so; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native" CARGO_BUILD_JOBS=2
b() { cd src; git checkout -q -f $1; [ -z "$3" ] || git apply $3; nice -n 19 cargo build --release -q --target-dir ../t 2>&1 | grep -A9 ^error; cp ../t/release/rustduck ../bin/$2; cd ..; echo "$2 $(date -u +%T)"; }
b 8a962e11 main; b 8a962e11 trace ../trace.patch; b v1.1 rd11; b v1.0 rd10; b 54b8bd2b e54; b 0cd24728 e0cd
for x in main trace; do echo $x $(echo bench | bin/$x | tail -1); done
mkdir -p mc; tar xzf mc.tgz -C mc; cp src/net/*.bin mc/experiments/chesscore-nnue/net/ 2>/dev/null
(cd src; git checkout -q -f 8a962e11; cp net/nnue.bin net/rel.bin ../mc/experiments/chesscore-nnue/net/)
for x in a b; do curl -sSfL "https://raw.githubusercontent.com/dukky/engine-learning/nets-own/policy-2048-xl.mcn.$x"; done > policy.mcn
echo "ff537cc7fafd4d7e77292df25a4716bf3d9072466150e1012e14fbc6dc9dbe39  policy.mcn" | sha256sum -c
(cd mc/experiments/gumbel-search; nice -n 19 cargo build --release -q 2>&1 | grep -A9 ^error; cp target/release/mcts_uci ~/so/bin/mcts)
echo BUILT
