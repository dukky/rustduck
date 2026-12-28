#!/bin/bash
# get_own.sh OUTDIR: study builds of Rustduck (patch_engine.py): release 1.1, and older versions as evaluators only.
set -euo pipefail
out=$1; mkdir -p "$out"
one() {  # name commit [light]
  git fetch -q --depth 1 origin "$2"
  d=$(mktemp -d); git archive FETCH_HEAD | tar x -C "$d"
  python3 scripts/top/patch_engine.py "$d" ${3:-}
  bin=$(sed -n 's/^name *= *"\(.*\)"/\1/p' "$d/Cargo.toml" | head -1)
  (cd "$d" && RUSTFLAGS="-C target-cpu=x86-64-v3" CARGO_TARGET_DIR="$RUNNER_TEMP/tgt-$1" cargo build --release --quiet)
  cp "$RUNNER_TEMP/tgt-$1/release/$bin" "$out/$1"
  echo "$1 $2: $(printf 'bench\nquit\n' | "$out/$1" | grep -i 'nodes searched')"
}
one rd11 072c5e6e186c96ed33847a32857c93742c923b48
one rd-dec13 7599a18f34c59980d65d5289742fb68500e41840 light
one rd-dec11 9ac13a553219d2a62f79a76fe4a90dcb60db5544 light
one rd-nov5 204d64652a00ff3896d9b3226c461d3bee80f7de light
