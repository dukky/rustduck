#!/bin/bash
# commit-check: no training: games.sh NET NAME [NET NAME...]: builds the engine with each net as an OpenBench worker does (make EVALFILE=) and prints its bench and checksums; the source is gm-src, a clean clone at the commit both sides use
cd ~/agent-runs/piece-narrow || exit 1; export PATH=$HOME/.cargo/bin:$PATH CARGO_BUILD_JOBS=2
exec 8> games.lock; flock -w 1800 8 || { echo 'another games.sh is running'; exit 1; }   # two at once swapped net files in one folder, 2 January
unset CARGO_TARGET_DIR; N="nice -n 19 taskset -c 4-7"; [ -d gm-src ] || git clone -q src gm-src; (cd gm-src; echo "source $(git rev-parse --short=8 HEAD) $(git status --short | wc -l) changes"); [ -z "$(cd gm-src; git status --short)" ] || { echo "gm-src is not clean"; exit 1; }
while [ $# -ge 2 ]; do
  (cd gm-src && $N make -s EVALFILE="$(realpath ../$1)" EXE=$HOME/agent-runs/piece-narrow/gm-$2) > gm-$2.out 2>&1 || { echo "$2: BUILD FAILED"; exit 1; }
  echo "$2: net $(sha256sum $1 | cut -c1-64) bench $(echo bench | $N ./gm-$2 2>&1 | tail -1)"; shift 2
done
