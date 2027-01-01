#!/bin/bash
# build.sh NAME:LINES:LINES_W...: engines to be priced, into bin/ beside this script (CARGO_TARGET_DIR set by the caller); base is built without lines
cd "$(dirname "$0")/../.." || exit 1; mkdir -p research/lines/bin; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
for a in "$@"; do IFS=: read n l w <<< "$a"
  (unset LINES LINES_W; [ -n "$l" ] && export LINES=$l LINES_W=${w:-64}; nice cargo build --release -j4 > /tmp/lines-build.log 2>&1 && cp $CARGO_TARGET_DIR/release/rustduck research/lines/bin/$n && echo built $n || tail -5 /tmp/lines-build.log)
done
[ -e research/lines/bin/base ] && cp research/lines/bin/base research/lines/bin/base2
