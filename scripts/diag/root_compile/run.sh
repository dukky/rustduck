#!/usr/bin/env bash
# From repo root on a test CPU. Arguments: tactical-rank-1229 folder, ap32h-s2 net.bin.ap
set -euo pipefail
here="$PWD/scripts/diag/root_compile"
work=$(mktemp -d)
echo "Output in $work"
python3 scripts/diag/reply/sample.py "$1" > "$work/sample"
git archive 902093d9 src Cargo.toml Cargo.lock net | tar -x -C "$work"
cp "$here"/{trace.rs,test.rs,report.py} "$work/"
ln -s "$(realpath "$2")" "$work/net.ap"
cd "$work"
echo 'include!("../trace.rs");' >> src/main.rs
python3 - <<'PY'
from pathlib import Path
for name, old, new in [
    ('main.rs', 'spawn(uci_main)', 'spawn(trace_roots)'),
    ('evalcache.rs', 'fn miss(&mut self, board: &Board, key: u64) -> i32 {',
     'fn miss(&mut self, board: &Board, key: u64) -> i32 {\n        crate::trace_eval(board);')
]:
    path = Path('src') / name
    text = path.read_text()
    assert text.count(old) == 1
    path.write_text(text.replace(old, new))
PY
RUSTFLAGS="-C target-cpu=native -Awarnings" cargo build --offline --release -j1
head -40 sample | ./target/release/rustduck > trace.log
rustc -O --edition 2021 -C target-cpu=native test.rs -o check
./check net.ap > results.txt
python3 report.py
