#!/bin/bash
# build.sh NAME H EXPERTS H1 [net]: speed-probe binaries out/NAME/{native,v3} (net made by mknet.py unless given)
set -eu
cd "$(dirname "$0")/../.."; O=$HOME/agent-runs/shape/out/$1; mkdir -p $O
export SHAPE_H=$2 SHAPE_E=$3 SHAPE_H1=$4 SHAPE_HEAD=1
[ $4 != 0 ] || export SHAPE_H1=32 SHAPE_HEAD=0   # H1 = 0: no layers after the transformer
if [ "$2 $3 $4" != "1536 4 32" ] || [ -n "${5:-}" ]; then
  export SHAPE_NET=${5:-$O/net.bin}; C="--cfg shape_net"
  [ -n "${5:-}" ] || python3 tools/shape/mknet.py net/nnue.bin src/nnue_layout.rs $SHAPE_NET --h $2 --experts $3 --h1 $4
else C=""; fi
for f in native:native v3:x86-64-v3; do
  RUSTFLAGS="-C target-cpu=${f#*:} $C" nice -n 19 taskset -c 4-7 ~/.cargo/bin/cargo build --release --quiet -j 2 2> $O/build.log || { tail -20 $O/build.log; exit 1; }
  cp target/release/rustduck $O/${f%%:*}
done
[ -n "${5:-}" ] || rm -f $O/net.bin
echo "built $1"
