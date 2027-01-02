#!/bin/bash
# land-pairs-net.sh NET NAME: from the trainer's finished files (NET, the rows beside it as NET.rel) of a full net with
# pawn pairs to a commit that OpenBench can play, branch nnue-NAME on top of BASE. Nothing leaves this machine without
# PUSH=1. Trust the exit code. The last line is "LANDED <commit> bench <n>, against <main's commit> bench <n>" or "FAILED <step>".
#
#   TRAINER   nnue-trainer of pawn-pairs-1231 or later; built from that branch if not given
#   SHA, REL_SHA   the files' sha256 as the training run wrote them; compared if given
#   BASE      the engine (origin/pawn-pairs-engine-0102); AGAINST: what it will play (origin/main)
#   REFIT=0   keeps the neuron order (speed only; fitting it takes 5 to 8 minutes)
#   VALS      held-out positions for the scale of the scores (val-g19.bin and t80/val-t80-mar.bin in ~/rustduck-data)
#   RESCALE=1 if the scores are more than 2% larger or smaller than those of AGAINST's net: brings them to its scale.
#             Without it the script stops there.
#   THREADS   for builds and tests (2); WORK: a folder for everything written here
set -Eeuo pipefail
{ # read whole before it runs, so that an edit meanwhile does no harm
[ $# = 2 ] || { sed -n '2,15p' "$0"; exit 64; }
NET=$(cd "$(dirname "$1")" && pwd)/$(basename "$1"); NAME=$2
REPO=$(cd "$(dirname "$0")/.." && pwd); BASE=${BASE:-origin/pawn-pairs-engine-0102}; AGAINST=${AGAINST:-origin/main}
WORK=${WORK:-$REPO/target/land-$NAME}; mkdir -p "$WORK"; WORK=$(cd "$WORK" && pwd); BRANCH=nnue-$NAME
export CARGO_BUILD_JOBS=${THREADS:-2} RUST_TEST_THREADS=${THREADS:-2}
case $(uname -m) in x86_64) export RUSTFLAGS="-C target-cpu=native" ;; esac
STEP=start; LOG=$WORK/land.log; : > "$LOG"
exec 3>&1
say() { echo "$(date -u +%T) $*" >> "$LOG"; echo "$(date -u +%T) $*" >&3; }
# Once, from wherever it happens: a step's own output goes to the log, so what is read from the log must not.
failed() {
  trap - ERR; set +eE; [ "$BASH_SUBSHELL" = 0 ] || exit 1
  tail -n 5 "$LOG" | cut -c1-300 | cat >&3; clean >> "$LOG" 2>&1; say "FAILED $STEP (log: $LOG)"; exit 1; }
trap failed ERR
# What was built here, about 700 MB.
clean() {
  cd "$REPO"; for d in new main scaled; do if [ -d "$WORK/$d" ]; then git worktree remove --force "$WORK/$d"; fi; done
  rm -rf "$WORK/target-new" "$WORK/target-main" "$WORK/trainer"; rm -f "$WORK/against.bin" "$WORK/against.bin.rel" "$WORK/against-joined.bin"
  git worktree prune; }
step() { STEP=$1; shift; local t=$SECONDS; "$@" >> "$LOG" 2>&1; say "$STEP: ok, $((SECONDS - t)) s"; }
sha() { if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
engine() { printf '%s\n' "${@:2}" quit | "$1" 2> /dev/null; }
nodes() { engine "$@" bench | sed -n 's/^Nodes searched *: *//p'; }

room() { local gb; gb=$(df -Pk "$WORK" | awk 'NR == 2 { print int($4 / 1048576) }'); echo "$gb GB free, 10 needed"; [ "$gb" -ge 10 ]; }
step "room on the disk" room
files() {
  echo "sizes of a net of 1,024 columns with relations and 906 pawn pairs, and the sums given"
  [ "$(wc -c < "$NET" | tr -d ' ')" = 100969760 ]
  [ "$(wc -c < "$NET.rel" | tr -d ' ')" = 77768704 ]
  [ -z "${SHA:-}" ] || [ "$(sha "$NET")" = "$SHA" ]
  [ -z "${REL_SHA:-}" ] || [ "$(sha "$NET.rel")" = "$REL_SHA" ]; }
step "files of the trainer" files
say "net $(sha "$NET"), rows $(sha "$NET.rel")"

STEP="commits"; cd "$REPO"; git fetch -q origin
base=$(git rev-parse "$BASE^{commit}"); against=$(git rev-parse "$AGAINST^{commit}")
if git rev-parse -q --verify "$BRANCH" > /dev/null; then say "FAILED: there is a branch $BRANCH already"; exit 1; fi
# The match is to show the net alone: the engine must hold all that the other side's has.
missing=$(git log --oneline "$base..$against" -- src Cargo.toml net)
[ -z "$missing" ] || { say "FAILED: $AGAINST has engine changes that $BASE lacks: $missing"; exit 1; }
say "engine $base, against $against"
# A server has no name of its own for commits: that of the engine's last one.
export GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
GIT_AUTHOR_NAME=$(git log -1 --format=%an "$base"); GIT_AUTHOR_EMAIL=$(git log -1 --format=%ae "$base")
GIT_COMMITTER_NAME=$GIT_AUTHOR_NAME; GIT_COMMITTER_EMAIL=$GIT_AUTHOR_EMAIL

trainer() {
  [ -z "${TRAINER:-}" ] || return 0
  rm -rf "$WORK/trainer"; mkdir "$WORK/trainer"; git archive origin/pawn-pairs-1231 tools/nnue-trainer scripts/diag | tar x -C "$WORK/trainer"
  (cd "$WORK/trainer/tools/nnue-trainer" && cargo build --release --quiet); }
step "trainer" trainer
TRAINER=${TRAINER:-$WORK/trainer/tools/nnue-trainer/target/release/nnue-trainer}
evals() { # the trainer's evaluations of the positions in $1
  "$TRAINER" fen-eval --net "$NET" --fens "$1" --buckets 8 --king-buckets kb64-a --head pairwise-skip --rel full --rel-width 512 --pawn-pairs near | grep '|' > "$2"
  [ "$(grep -c . "$1")" = "$(grep -c . "$2")" ]; }
# The scores' scale against the other side's net. The engine's margins are in centipawns, so a net that speaks louder
# would play with other margins, and the match would measure that too.
VALS=${VALS:-$HOME/rustduck-data/val-g19.bin $HOME/rustduck-data/t80/val-t80-mar.bin}
scale0=$(git show "$base:src/nnue.rs" | sed -n 's/^pub(crate) const SCALE: i32 = \([0-9]*\);.*/\1/p'); scale=$scale0
fit() {
  { git show "$against:net/nnue.bin"; git show "$against:net/rel.bin"; } > "$WORK/against-joined.bin"
  python3 scripts/net_pack.py --unpack "$WORK/against-joined.bin" "$WORK/against.bin" --hidden 1024 --kb 64
  python3 scripts/net_scale.py "$TRAINER" "$NET" "$WORK/against.bin" "$WORK/factor" $VALS -- --pawn-pairs near; }
step "scale of the scores" fit; grep -E "new net's scores|^factor" "$LOG" >&3
factor=$(cat "$WORK/factor")
if ! python3 -c "import sys; sys.exit(abs($factor - 1) > 0.02)"; then
  STEP="the scores are $factor of the other net's, more than 2% off: RESCALE=1 brings them to its scale"
  [ "${RESCALE:-0}" = 1 ]
  # The last layer and the skip times one number are the whole score times it, so it goes into the one constant the sum is
  # multiplied by: exact. Done in the weights, the skip's steps of 1/64 moved scores by 25 centipawns (rms, factor 1.03).
  scale=$(python3 -c "print(round($scale0 / $factor))"); say "scores brought to the other net's scale: SCALE $scale0 -> $scale"
fi
ratio=$(python3 -c "print($scale / $scale0)")
times() { awk -F'|' -v f="$ratio" '{ printf "%s| %.6f\n", $1, $NF * f }' "$1" > "$1.x"; mv "$1.x" "$1"; }
fixture() {
  git show "$base:net/head_fixture.txt" | sed 's/ *|[^|]*$//' > "$WORK/fixture.fens"; [ "$(grep -c . "$WORK/fixture.fens")" -ge 2000 ]
  evals "$WORK/fixture.fens" "$WORK/fixture.txt"; times "$WORK/fixture.txt"; }
step "trainer's evaluations of the fixture" fixture
step "packed into bytes" python3 scripts/net_pack.py "$NET" "$WORK/packed.bin" --hidden 1024 --kb 64

onto=$base
if [ "$scale" != "$scale0" ]; then
  STEP="scale in the engine"; if [ -d "$WORK/scaled" ]; then git worktree remove --force "$WORK/scaled"; fi
  git worktree add -q --detach "$WORK/scaled" "$base"
  sed "s/^pub(crate) const SCALE: i32 = $scale0;/pub(crate) const SCALE: i32 = $scale;/" "$WORK/scaled/src/nnue.rs" > "$WORK/nnue.rs"; mv "$WORK/nnue.rs" "$WORK/scaled/src/nnue.rs"
  [ "$(git -C "$WORK/scaled" diff --numstat | tr '\t' ' ')" = "1 1 src/nnue.rs" ]
  git -C "$WORK/scaled" commit -q -a -m "scale"; onto=$(git -C "$WORK/scaled" rev-parse HEAD)
fi
refit=(); [ "${REFIT:-1}" = 1 ] || refit=(--no-refit)
embed() {
  python3 scripts/netloop.py embed --net "$WORK/packed.bin" --name "$NAME" --base "$onto" --hidden 1024 --buckets 8 --king-buckets kb64-a --head \
    --fixture "$WORK/fixture.txt" --no-push --no-record --allow-incomplete-record ${refit[@]+"${refit[@]}"} --notes "Full net with attack inputs and pawn pairs (906 rows, 256 columns of each half)."; }
step "embedded: all tests, perft, selftest, bench" embed
bench=$(git log -1 --format=%B "$BRANCH" | sed -n 's/^Bench: //p'); [ -n "$bench" ]

STEP="checkouts"; old() { git worktree remove --force "$1" 2> /dev/null || rm -rf "$1"; }
old "$WORK/new"; old "$WORK/main"; git worktree prune
git worktree add -q --detach "$WORK/new" "$BRANCH"; git worktree add -q --detach "$WORK/main" "$against"
builds() { for d in new main; do (cd "$WORK/$d" && CARGO_TARGET_DIR=$WORK/target-$d cargo build --release --quiet); done; }
step "both engines" builds
new=$WORK/target-new/release/rustduck; main=$WORK/target-main/release/rustduck; b0=$(nodes "$main")
benches() {
  local hash; hash=$(engine "$new" evalhash | grep 'eval hash'); echo "bench of the commit $bench, main's $b0; $hash"
  [ "$(nodes "$new")" = "$bench" ]
  # As on machines without AVX-512 (elsewhere the same again), and from a file.
  [ "$(RUSTDUCK_NO_AVX512=1 nodes "$new")" = "$bench" ]
  [ "$(RUSTDUCK_NO_AVX512=1 engine "$new" evalhash | grep 'eval hash')" = "$hash" ]
  [ "$(nodes "$new" "setoption name EvalFile value $WORK/packed.bin")" = "$bench" ]
  # Without a net it is main.
  [ "$(nodes "$new" "setoption name UseNNUE value false")" = "$(nodes "$main" "setoption name UseNNUE value false")" ]; }
step "bench on each path, from a file, and without a net" benches
points() { # 6,000 positions walked by updates, before rounding
  (cd "$WORK/new" && RUSTDUCK_POINTS=$WORK/points.txt RUSTDUCK_POINTS_N=6000 CARGO_TARGET_DIR=$WORK/target-new cargo test --release --quiet net_points -- --ignored)
  cut -d'|' -f1 "$WORK/points.txt" > "$WORK/points.fens"; evals "$WORK/points.fens" "$WORK/points.evals"; times "$WORK/points.evals"
  python3 - "$WORK/points.txt" "$WORK/points.evals" <<'X'
import sys
a, b = [[x.split("|") for x in open(f) if x.strip()] for f in sys.argv[1:]]
assert len(a) == len(b) >= 5000 and all(x[0].split() == y[0].split() for x, y in zip(a, b))
# Before rounding, in centipawns; the trainer's 32-bit floats are coarser for large scores.
d = [abs(float(x[5]) - float(y[-1])) / max(1, abs(float(y[-1])) / 1000) for x, y in zip(a, b)]
off = sum(abs(int(x[6]) - max(-20000, min(20000, float(x[5])))) > 0.5001 for x in a)
print(f"{len(d)} positions, {len({x[6] for x in a})} scores: engine against trainer mean {sum(d) / len(d):.5f}, most {max(d):.5f}; {off} off the rounding")
sys.exit(max(d) > 0.02 or off > 0)
X
}
step "engine against trainer on 6,000 positions" points; grep 'engine against trainer mean' "$LOG" | tail -1 >&3

commit() {
  cd "$WORK/new"; git checkout -q "$BRANCH" 2> /dev/null || git checkout -q --detach "$BRANCH"
  for f in net/nnue.bin net/rel.bin; do [ "$(wc -c < $f)" -lt 100000000 ]; done
  order=$(git log -1 --format=%B | grep -i '^neuron order' || echo 'Neuron order as before.')
  git reset -q --soft "$base"
  git commit -q -F - <<X
Full net with attack inputs and pawn pairs ($NAME) [skip ci]

1,024 columns, 512 of them also with relations, the other 512 with pairs of pawns that can still matter to each other.
Files of the trainer: sha256 $(sha "$NET"), rows $(sha "$NET.rel").
$order
Scores on held-out positions $factor of those of the net of ${against:0:8}$([ "$scale" = "$scale0" ] || echo "; brought to them: SCALE $scale0 -> $scale").

Bench: $bench

Co-Authored-By: Claude Code <noreply@anthropic.com>
Claude-Session: https://claude.ai/code/session_01RJs7Dxos7dFpMq12X9vUCh
X
  git branch -f "$BRANCH" HEAD 2> /dev/null || true
  [ "$(git rev-parse "$BRANCH")" = "$(git rev-parse HEAD)" ]
  [ -z "$(git status --porcelain --untracked-files=no)" ]
  cd "$REPO"; }
step "commit" commit
C=$(git rev-parse "$BRANCH")
if [ "${PUSH:-0}" = 1 ]; then
  push() { git push -q origin "$C:refs/heads/$BRANCH"; [ "$(git ls-remote origin "refs/heads/$BRANCH" | cut -f1)" = "$C" ]; }
  step "push" push
else say "not pushed: git push origin $C:refs/heads/$BRANCH"; fi
step "own builds removed" clean
say "$SECONDS s. OpenBench: dev $BRANCH $C bench $bench; base $against bench $b0"
say "LANDED $C bench $bench, against $against bench $b0"
exit
}
