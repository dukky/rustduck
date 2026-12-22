#!/bin/bash
# After q4_full_run.py: export with the finer output layer, check against the trainer, embed with a fitted neuron order.
# Ends with a pushed branch nnue-q4-full; plays nothing and queues nothing. Laptop, or a server with SLOT=~/agents/slot.sh; one thread, about 1 hour.
# Needs layouts-main (the kb16m-q4 engine) on main.   usage: q4_full_after.sh <main checkout>
# NO_PUSH=1: files already in W (done.json, net.bin, net.raw, fit.bin, val-g13.bin, val-g19.bin), nothing is pushed:
# a server run (then push nnue-$NAME by hand) or a rehearsal (with NAME and BASE).
# commit-check: value: the only way from the trained net to its games; ~1 h of laptop CPU; no cheaper alternative
set -euo pipefail
REPO=$(cd "$1" && pwd); W=${W:-$HOME/rustduck-data/q4-full}; BASE=${BASE:-origin/main}; SSH=$HOME/rustduck-data/dssh; L=${SLOT:-$HOME/agent-runs/lap.sh}
KB=kb16m-q4; NAME=${NAME:-q4-full}; mkdir -p "$W"; cd "$W"
say() { echo "$(date -u +%H:%M:%S) $*"; }
sha() { python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$1"; }
fetch() { # <remote file> <local file>: copied whole or not at all
  local want; want=$($SSH "sha256sum $1" | cut -d' ' -f1)
  [ -s "$2" ] && [ "$(sha "$2")" = "$want" ] && return
  $SSH "cat $1" > "$2.part"; [ "$(sha "$2.part")" = "$want" ] || { say "copy of $1 is damaged"; exit 1; }; mv "$2.part" "$2"; }

if [ -z "${NO_PUSH:-}" ]; then
  $SSH 'cat ~/agent-runs/q4-full/done.json' > done.json
  net=$(python3 -c 'import json;print(json.load(open("done.json"))["net"])')
  fetch "$net" net.bin; fetch "${net%.bin}.wts" net.raw
fi
[ "$(sha net.bin)" = "$(python3 -c 'import json;print(json.load(open("done.json"))["sha256"])')" ]
# The run's trainer calls kb16m-q4 layout 10, the trainer on main 13 (10 was used twice). Main's trainer tells the two
# apart by rows that stayed 0; rows that began as another net's never are 0, so the number is changed here.
python3 - <<'P'
b = bytearray(open("net.raw", "rb").read())
assert (b[:8], len(b), b[20]) == (b"RFNNT2\0\0", 40 + 2 * 151851552, 10), "not the weights of a kb16m-q4 net"
b[20] = 13
open("net.wts", "wb").write(b)
P

git -C "$REPO" fetch -q origin
git -C "$REPO" grep -q LAYOUT_KB16M_Q4 "$BASE" -- src/nnue.rs || { say "$BASE has no kb16m-q4 layout yet"; exit 1; }
[ -d wt ] || git -C "$REPO" worktree add -q -B $NAME-fixture "$W/wt" "$BASE"
export CARGO_TARGET_DIR=$W/trainer-target
$L cargo build --release --features h1-32 --manifest-path wt/tools/nnue-trainer/Cargo.toml
T=$W/trainer-target/release/nnue-trainer; unset CARGO_TARGET_DIR

# 200,000 training positions per output bucket (the rarest holds 8% of them); val sets only report.
[ -s fit.bin ] || { $SSH 'cd ~/agent-runs/q4-full; [ -s fit.bin ] || ~/agent-runs/cpu.sh tgt/release/nnue-trainer sample --list ~/agent-runs/gpu1221/mix-files.txt --n 3000000 --seed 78 --out fit.bin' ; fetch '~/agent-runs/q4-full/fit.bin' fit.bin; }
for v in val-g13 val-g19; do [ -s $v.bin ] || fetch "~/rustduck-data/$v.bin" $v.bin; done
[ -s fine.bin ] || { $L "$T" outfit --net net.wts --data fit.bin --king-buckets $KB --threads 1 --val val-g13.bin --val val-g19.bin --out fine.part.bin > outfit.log; mv fine.part.bin fine.bin; }
grep -E '^(float|plain export|fitted export)' outfit.log
python3 - <<'P'
import re
r = re.findall(r"^(float|plain export|fitted export) \S*(val-g1[39])\S* ([\d.]+)", open("outfit.log").read(), re.M)
v = {(a, b): float(c) for a, b, c in r}
for s in ("val-g13", "val-g19"):
    assert v["fitted export", s] <= v["plain export", s], f"the finer output layer is worse on {s}"
P

# Engine against trainer: the plain export first (features, head), then the fixture of the shipped file.
(cd wt && $L python3 scripts/head_check.py --jobs 1 --net "$W/net.bin" --hidden 1536 --h1 32 --king-buckets $KB \
  --records "$W/val-g19.bin" --n 2000 --trainer "$T" --workdir "$W/check")
"$T" fen-eval --net fine.bin --buckets 8 --king-buckets $KB --fens check/fens.txt > wt/net/head_fixture.txt
[ "$(wc -l < wt/net/head_fixture.txt)" -ge 2000 ]
git -C wt add net/head_fixture.txt
git -C wt diff --cached --quiet || git -C wt commit -q -m "Head fixture of the q4-full net [skip ci]" \
  -m "Co-Authored-By: Claude Code <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01RJs7Dxos7dFpMq12X9vUCh"

# Embeds, refits the neuron order, runs every test, perft, selftest and bench, and pushes nnue-q4-full.
(cd wt && $L python3 scripts/netloop.py embed --net "$W/fine.bin" --name $NAME --base $NAME-fixture --hidden 1536 --buckets 8 \
  --king-buckets $KB --head ${NO_PUSH:+--no-push} --no-record --allow-incomplete-record --notes "Full-size queen routing, docs/archive/q4-full-run.md")
say "branch nnue-$NAME is ready: review it, then the fixed-node games"
