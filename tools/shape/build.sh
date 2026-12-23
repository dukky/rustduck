#!/bin/bash
# build.sh NAME "ENV=.. ENV=.." [mknet args]: speed-probe binaries out/NAME/{native,v3}. Run through cpu.sh on the desktop.
# No mknet args: the shipped net (plain i16 path, neuron order from the layout file).
set -eu
cd "$(dirname "$0")/../.."; O=$HOME/agent-runs/net-heads/out/$1; mkdir -p $O; C=""
for e in $2; do export "$e"; done
if [ -n "${3:-}" ]; then
  export SHAPE_NET=$O/net.bin; C="--cfg shape_net"
  python3 tools/shape/mknet.py net/nnue.bin src/nnue_layout.rs $SHAPE_NET $3
fi
for f in ${PATHS_:-native:native v3:x86-64-v3}; do
  RUSTFLAGS="-C target-cpu=${f#*:} $C" cargo build --release --quiet 2> $O/build.log || { tail -20 $O/build.log; exit 1; }
  cp target/release/rustduck $O/${f%%:*}
done
rm -f $O/net.bin; echo "built $1"
