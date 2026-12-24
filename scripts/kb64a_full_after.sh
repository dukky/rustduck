#!/bin/bash
# After kb64a_full_run.py: export with the finer output layer, check against the trainer, embed with a fitted neuron order.
# Ends with a pushed branch nnue-kb64a-full; plays nothing and queues nothing. Laptop, or a server with SLOT=~/agents/slot.sh;
# one thread, 1 to 1.5 hours. Needs the kb64-a engine on main (or BASE=<branch that has it>).   usage: kb64a_full_after.sh <main checkout>
# NO_PUSH=1: files already in W (done.json, net.bin, net.wts, fit.bin, the three val sets), nothing is pushed:
# a server run (then push nnue-$NAME by hand) or a rehearsal (with NAME and BASE).
# commit-check: value: the only way from the trained net to its games; ~1 h of one CPU thread; no cheaper alternative
# SHAPE=skip|h16|both: a net of a split run (docs/kb64a-split-run.md). `skip` and `both` have no linear output, so the step that fits
# its integers (outfit) is left out: it would put weights there that the engine never reads, and a bias that counts on them.
set -euo pipefail
SHAPE=${SHAPE:-full}; H1=32; SKIP=
case $SHAPE in full) ;; skip) SKIP=1 ;; h16) H1=16 ;; both) H1=16; SKIP=1 ;; *) echo "unknown shape $SHAPE"; exit 64 ;; esac
RUNNAME=kb64a-$SHAPE
# Where things are. The run may be on another machine than the data: a rented run is copied to the
# desktop by kb64a_pull.py first, so the defaults fit it too; RUN_SSH and RUN_DIR for another place.
REPO=$(cd "$1" && pwd); W=${W:-$HOME/rustduck-data/$RUNNAME}; BASE=${BASE:-origin/main}; ROUTE=${ROUTE:-full}
DATA_SSH=${DATA_SSH:-$HOME/rustduck-data/dssh}; DATA_DIR=${DATA_DIR:-'~/rustduck-data'}; AGENTS=${AGENTS:-'~/agent-runs'}
RUN_SSH=${RUN_SSH:-$DATA_SSH}; RUN_DIR=${RUN_DIR:-"~/agent-runs/$RUNNAME"}; L=${SLOT:-$HOME/agent-runs/lap.sh}
KB=kb64-a; NAME=${NAME:-$RUNNAME}; VALS="val-g13 val-g19 val-t80-mar"; mkdir -p "$W"; cd "$W"
say() { echo "$(date -u +%H:%M:%S) $*"; }
sha() { python3 -c 'import hashlib,sys;print(hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest())' "$1"; }
fetch() { # <ssh command> <remote file> <local file>: copied whole or not at all
  local want; want=$($1 "sha256sum $2" | cut -d' ' -f1); [ -n "$want" ]
  [ -s "$3" ] && [ "$(sha "$3")" = "$want" ] && return
  $1 "cat $2" > "$3.part"; [ "$(sha "$3.part")" = "$want" ] || { say "copy of $2 is damaged"; exit 1; }; mv "$3.part" "$3"; }

if [ -z "${NO_PUSH:-}" ]; then
  $RUN_SSH "cat $RUN_DIR/$ROUTE/done.json" > done.json
  net=$RUN_DIR/$ROUTE/$(python3 -c 'import json;print(json.load(open("done.json"))["net"].split("/")[-1])')   # wherever the run is now
  fetch "$RUN_SSH" "$net" net.bin; fetch "$RUN_SSH" "${net%.bin}.wts" net.wts
  # 200,000 training positions per output bucket (the rarest holds 8% of them); val sets only report.
  [ -s fit.bin ] || { $DATA_SSH "mkdir -p $AGENTS/kb64a-full; cd $AGENTS/kb64a-full; [ -s fit.bin ] || $AGENTS/cpu.sh $AGENTS/q4-merge/bin/nnue-trainer sample --list $AGENTS/gpu1221/mix-files.txt --n 3000000 --seed 78 --out fit.bin"
    fetch "$DATA_SSH" "$AGENTS/kb64a-full/fit.bin" fit.bin; }
  fetch "$DATA_SSH" "$DATA_DIR/val-g13.bin" val-g13.bin; fetch "$DATA_SSH" "$DATA_DIR/val-g19.bin" val-g19.bin
  fetch "$DATA_SSH" "$DATA_DIR/t80/val-t80-mar.bin" val-t80-mar.bin
fi
for f in fit $VALS; do [ -s "$f.bin" ] || { say "$W/$f.bin is missing"; exit 1; }; done
[ "$(sha net.bin)" = "$(python3 -c 'import json;print(json.load(open("done.json"))["sha256"])')" ]
git -C "$REPO" fetch -q origin
git -C "$REPO" grep -q LAYOUT_KB64_A "$BASE" -- src/nnue.rs || { say "$BASE has no kb64-a layout yet"; exit 1; }
[ -d wt ] || git -C "$REPO" worktree add -q -B $NAME-fixture "$W/wt" "$BASE"
export CARGO_TARGET_DIR=$W/trainer-target
$L cargo build --release $([ $H1 = 16 ] || echo --features h1-32) --manifest-path wt/tools/nnue-trainer/Cargo.toml
T=$W/trainer-target/release/nnue-trainer; unset CARGO_TARGET_DIR

if [ -z "$SKIP" ]; then
vals=(); for v in $VALS; do vals+=(--val $v.bin); done
[ -s fine.bin ] || { $L "$T" outfit --net net.wts --data fit.bin --king-buckets $KB --threads 1 "${vals[@]}" --out fine.part.bin > outfit.log; mv fine.part.bin fine.bin; }
grep -E '^(float|plain export|fitted export)' outfit.log
python3 - <<'P'
import re
r = re.findall(r"^(float|plain export|fitted export) \S*(val-g1[39]|val-t80-mar)\S* ([\d.]+)", open("outfit.log").read(), re.M)
v = {(a, b): float(c) for a, b, c in r}
for s in ("val-g13", "val-g19", "val-t80-mar"):
    assert v["fitted export", s] <= v["plain export", s], f"the finer output layer is worse on {s}"
mean = (v["fitted export", "val-g19"] + v["fitted export", "val-t80-mar"]) / 2
print(f"rule 1: mean of val-g19 and T80 March {mean:.6f}, shipped 0.021148: {mean - 0.021148:+.6f}, needed -0.000020:",
      "games" if mean <= 0.021128 + 1e-9 else "CLOSED, no games")
P
else
  cp net.bin fine.bin     # the plain export of the 8-bit stage
  python3 -c 'import json; print("losses of the plain export:", json.load(open("done.json"))["losses"])'
fi
# The engine's head must be this net's, also in the branch that is pushed.
sed -i.bak -E "s/^(pub\(crate\) const H1: usize = )[0-9]+;/\1$H1;/; s/^(pub\(crate\) const SKIP: bool = )[a-z]+;/\1$([ -n "$SKIP" ] && echo true || echo false);/" wt/src/nnue_head.rs; rm wt/src/nnue_head.rs.bak
grep -q "const H1: usize = $H1;" wt/src/nnue_head.rs

# Engine against trainer: the plain export first (features, head), then the fixture of the shipped file.
(cd wt && $L python3 scripts/head_check.py --jobs 1 --net "$W/net.bin" --hidden 1536 --h1 $H1 ${SKIP:+--skip-head} --king-buckets $KB \
  --records "$W/val-g19.bin" --n 2000 --trainer "$T" --workdir "$W/check")
"$T" fen-eval --net fine.bin --buckets 8 --king-buckets $KB ${SKIP:+--head pairwise-skip} --fens check/fens.txt > wt/net/head_fixture.txt
[ "$(wc -l < wt/net/head_fixture.txt)" -ge 2000 ]
git -C wt add net/head_fixture.txt src/nnue_head.rs
git -C wt diff --cached --quiet || git -C wt commit -q -m "Head and fixture of the $NAME net [skip ci]" \
  -m "Co-Authored-By: Claude Code <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01RJs7Dxos7dFpMq12X9vUCh"

# Embeds, refits the neuron order, runs every test, perft, selftest and bench, and pushes nnue-kb64a-full.
(cd wt && $L python3 scripts/netloop.py embed --net "$W/fine.bin" --name $NAME --base $NAME-fixture --hidden 1536 --buckets 8 \
  --king-buckets $KB --head ${NO_PUSH:+--no-push} --no-record --allow-incomplete-record --notes "Full-size kb64-a net ($SHAPE), docs/archive/kb64a-full-run.md")
say "branch nnue-$NAME is ready: review it, then the fixed-node games"
