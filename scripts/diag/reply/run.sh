#!/usr/bin/env bash
# Run from repo root, on a free test CPU. Argument is the tactical-rank-1229 data directory.
set -euo pipefail
here="$PWD/scripts/diag/reply"
work=$(mktemp -d)
echo "Output in $work"
python3 "$here/sample.py" "$1" > "$work/sample"
git archive 902093d9 src Cargo.toml Cargo.lock net | tar -x -C "$work"
git show 46d8ce8e:research/bet-second-opinion-1231/chesslib.py > "$work/chesslib.py"
cp "$here/probe.rs" "$work/"
cd "$work"
echo 'include!("../probe.rs");' >> src/search.rs
python3 - <<'PY'
from pathlib import Path
p = Path('src/main.rs')
s = p.read_text()
assert s.count('spawn(uci_main)') == 1
p.write_text(s.replace('spawn(uci_main)', 'spawn(search::reply_probe)'))
PY
export RUSTFLAGS="-C target-cpu=native -Awarnings"
cargo build --release --offline -j1
target/release/rustduck < sample > out 2> times
python3 "$here/report.py" out times
python3 "$here/trace.py"
cargo build --release --offline -j1
target/release/rustduck < sample > traced 2> log
cmp out traced
grep '^tried ' log | gzip -c > tried.gz
PYTHONPATH="$work:$here/.." python3 "$here/edges.py" sample out tried.gz
python3 "$here/narrow.py"
cargo build --release --offline -j1
target/release/rustduck < sample > narrow 2> narrowlog
grep '^tried ' narrowlog | gzip -c > narrow.gz
PYTHONPATH="$work:$here/.." python3 "$here/windows.py" sample out narrow narrow.gz
