#!/bin/bash
# build.sh OUTDIR JOBS: the engines of shapes.txt, from the root of a clone; each line: name COLUMNS RELATIONS FIRST_LAYER DEEP FUNCTION
O=$1; J=$2; R=$PWD; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"; mkdir -p $O/src
one() {
  n=$1; shift; [ -x $O/$n ] && exit; D=$O/src/$n; rm -rf $D; git clone -q --shared . $D && cd $D || exit 1
  { git apply scripts/diag/netsize/netsize.patch && python3 scripts/diag/netsize/shape.py "$@" && cargo build --release; } > $O/$n.log 2>&1
  cp target/release/rustduck $O/$n && cd / && rm -rf $D || echo "FAILED $n: $(grep -m1 ^error $O/$n.log)"
}
export -f one; export O R
grep -v '^#' scripts/diag/netsize/shapes.txt | xargs -P $J -L 1 bash -c 'one "$@"' _
for n in $(grep -v '^#' scripts/diag/netsize/shapes.txt | awk '{ print $1 }'); do echo "$n $(printf 'bench\nquit\n' | $O/$n 2>&1 | grep -iE 'nodes|searched' | tail -1)"; done
