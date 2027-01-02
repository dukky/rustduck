#!/bin/bash
# From a fresh checkout of this branch with DATA pointing to the existing data directory.
set -euo pipefail
: "${DATA:?set DATA to the project data directory}"
export DATA
unset RD_AUX RD_SHUFFLE RD_SPLIT_TARGET RD_SEPARATE REF TRAIN
dir=research/ensemble-0102
d=tmp/ens
mkdir -p tmp
mkdir "$d"
head -c 134217728 "$DATA/t80rl/rl-lc0-tail.bin" >"$d/train.bin"
python3 - <<'PY'
import hashlib
from pathlib import Path
assert hashlib.sha256(Path("tmp/ens/train.bin").read_bytes()).hexdigest() == "3508967ad6c44eb0c0b7d3fb5b3d49dbc8ec9a4cd3208d9f72e17f7aac6c8ce3"
PY
cmp "$DATA/val-current.bin" "$DATA/kb64a-mix/val-g19.bin"
git archive a21c76ed tools/nnue-trainer | tar -x -C "$d"
cargo build --offline -j1 --release --manifest-path "$d/tools/nnue-trainer/Cargo.toml"
cp "$d/tools/nnue-trainer/target/release/nnue-trainer" "$d/trainer"
bash "$dir/train.sh" original 1
cargo test --offline -j1 --release --manifest-path tools/nnue-trainer/Cargo.toml --lib -- --test-threads=1
cargo build --offline -j1 --release --manifest-path tools/nnue-trainer/Cargo.toml
cp tools/nnue-trainer/target/release/nnue-trainer "$d/trainer"
cp "$d/trainer" "$d/probe"
bash "$dir/train.sh" base1 1
cmp "$d/base1.bin" "$d/original.bin"
RD_AUX=.25 bash "$dir/train.sh" fixed1 1
bash "$dir/screen.sh"
bash "$dir/extra.sh"
bash "$dir/structure.sh" 1 2
bash "$dir/probe.sh" base{1,2,3} fixed{1,2,3} random{1,2,3} special{1,2,3} mask{1,2} both{1,2}
bash "$dir/weak.sh"
for i in 1 2 3; do
    "$d/probe" ensemble-probe --head pairwise-skip "$d/base$i.e1.bin" "$d/base$i.bin" "$DATA/val-current.bin" >"$d/epoch$i.g19.tsv"
done
python3 "$dir/report.py" --collect
bash "$dir/extract.sh"
rustc -O --edition 2021 "$dir/champion.rs" -o "$d/fit"
(cd "$d" && ./fit >champion.csv)
cat "$d/champion.csv"
