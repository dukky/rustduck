#!/usr/bin/env bash
# Run from the repo root with the original joined ap32h-s2 checkpoint and judge.txt.
set -euo pipefail
net=$(realpath "${1:?joined ap32h-s2.bin}")
judge=$(realpath "${2:?tactical-rank-1229 judge.txt}")
work=$(mktemp -d)
here=$PWD/scripts/diag/root_compile
echo "Replay outputs in $work"
python3 - "$net" "$judge" "$work/roots.txt" <<'PY'
import hashlib
from pathlib import Path
import random
import sys

with open(sys.argv[1], "rb") as net:
    expected = "380fdfa56beec07495259423bd155d66cb80c25b377b0d8cbf0d6ad8abc5e947"
    if hashlib.file_digest(net, "sha256").hexdigest() != expected:
        raise ValueError("wrong joined ap32h-s2 checkpoint")
rows = [line.split("|", 2)[:2] for line in Path(sys.argv[2]).read_text().splitlines()]

def opening(position):
    return " ".join(position.split(" moves ", 1)[0].split()[:5])

seen = {opening(position) for _, position in rows[:40]}
pool = []
for key, position in rows[40:]:
    stem = opening(position)
    if stem not in seen:
        seen.add(stem)
        pool.append((key, position))
roots = random.Random(20270102).sample(pool, 64)
Path(sys.argv[3]).write_text("".join(f"{key}|{position}\n" for key, position in roots))
PY
mkdir -p "$work/engine/net"
git archive 5eb6d942 src Cargo.toml Cargo.lock | tar -x -C "$work/engine"
python3 "$here/ceiling_build.py" "$work/engine"
cp "$here/ceiling.rs" "$work/engine/"
ln -s "$net" "$work/engine/net/nnue.bin"
touch "$work/engine/net/rel.bin"
cd "$work/engine"
cargo build --offline --release > ../build.log 2>&1
target/release/rustduck ../ceiling.tsv 25000 < ../roots.txt > ../search.log
python3 "$here/ceiling_report.py" ../ceiling.tsv
