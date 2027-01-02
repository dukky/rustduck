#!/bin/bash
set -eu
work=$PWD/tmp/parts
mkdir -p "$work/main"
git archive 8c8e957d src net Cargo.toml Cargo.lock | tar -x -C "$work/main"
cp scripts/diag/root_compile/trace.rs "$work/main/"
cd "$work/main"
echo 'include!("../trace.rs");' >> src/main.rs
python3 - <<'PY'
from pathlib import Path
for filename, old, new in [('main.rs','spawn(uci_main)','spawn(trace_roots)'), ('evalcache.rs','fn miss(&mut self, board: &Board, key: u64) -> i32 {','fn miss(&mut self, board: &Board, key: u64) -> i32 {\n        crate::trace_eval(board);')]:
    p=Path('src')/filename
    s=p.read_text()
    assert s.count(old)==1
    p.write_text(s.replace(old,new))
PY
cargo build --offline --release -j1
target/release/rustduck < ../roots.txt >../trace.log
