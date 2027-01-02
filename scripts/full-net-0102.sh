#!/bin/bash
# The next full-size net on our own card: today's shape with pawn pairs (docs/full-net-2027-01-02.md).
# After a rented card that did part of it: kb64a_split_home.sh h1024pp instead.
# full-net-0102.sh SHAPE [check]   `check`: everything that needs no card; starts nothing. SHAPE:
#   h1024pp    the whole net from nothing: 74.7 billion positions, about 30 hours
#   h1024pp2   once h1024pp's first stage is at home (ours or a rented card's): the second stage and then the rounding stage, 40.6 billion, about 15.5 hours.
#              Own folder; the net that is being played is only read.
# commit-check: the next full net, owner's start; the alternative is another 1/10 arm in the same night
set -u; S=${1:?shape}; R=~/agent-runs/kb64a-$S; here=$(cd "$(dirname "$0")/.." && pwd); G=~/agent-runs/gpu-search
case $S in h1024pp|h1024pp2) ;; *) echo "no shape $S"; exit 2;; esac
mkdir -p "$R"; cd "$R" || exit 1
say() { echo "$(date -u +%FT%TZ) $*" | tee -a launch.log; }
die() { say "FAILED: $*"; exit 1; }
[ -z "$(git -C "$here" status --porcelain --untracked-files=no)" ] || die "$here has changes"
# 30 GB before a start: the run wants 29 (22 and 7), and 7 of them are its checkpoints
[ "$(df --output=avail -BG / | tail -1 | tr -dc 0-9)" -ge 30 ] || die "less than 30 GB free on /"
nice -n 19 python3 "$here/scripts/kb64a_full_run.py" prepare --machine desktop --route full --shape $S > pin.new || die "pin"
if [ -s pin.json ]; then cmp -s pin.new pin.json || die "inputs or script differ from pin.json (the one that was read)"; rm pin.new; else mv pin.new pin.json; fi
h=$(sha256sum pin.json | cut -d' ' -f1); say "pin $h, script $(git -C "$here" rev-parse --short=8 HEAD)"
[ "${2:-}" = check ] && { say "CHECK OK, nothing started"; exit 0; }
say "waiting for the card"
$G/turn.sh kb64a-$S now python3 "$here/scripts/kb64a_full_run.py" run --wait --pin "$R/pin.json" --pin-sha256 $h >> run.out 2>&1
say "ENDED rc $?"
