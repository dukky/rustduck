#!/bin/bash
# build.sh NAME:LINES:LINES_W:DROP...: engines to be priced, into bin/ beside this script (CARGO_TARGET_DIR set by the caller); base is built without lines
cd "$(dirname "$0")/../.." || exit 1; mkdir -p research/lines/bin; export PATH=$HOME/.cargo/bin:$PATH RUSTFLAGS="-C target-cpu=native"
# ZERO=1: all relation rows zero, so that engines with fewer of them search the same tree
if [ -n "$ZERO" ]; then trap 'git checkout -q net/rel.bin' EXIT; python3 -c "
import zlib
n, r = open('net/nnue.bin', 'rb').read(), bytearray(open('net/rel.bin', 'rb').read())
r[16:] = bytes(len(r) - 16); r[12:16] = zlib.adler32(n + r[16:]).to_bytes(4, 'little'); open('net/rel.bin', 'wb').write(r)"; fi
for a in "$@"; do IFS=: read n l w d <<< "$a"
  (unset LINES LINES_W REL_DROP; [ -n "$d" ] && export REL_DROP=1; [ -n "$l" ] && export LINES=$l LINES_W=${w:-64}; nice cargo build --release -j4 > /tmp/lines-build.log 2>&1 && cp $CARGO_TARGET_DIR/release/rustduck research/lines/bin/$n && echo built $n || tail -5 /tmp/lines-build.log)
done
[ -e research/lines/bin/base ] && cp research/lines/bin/base research/lines/bin/base2
