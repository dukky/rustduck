#!/bin/bash
# The desktop's half of a split run (docs/kb64a-split-run.md): takes over what came home, then waits for the GPU and trains to the end.
# The same command goes on after a stop or a reboot.   usage: nohup setsid kb64a_split_home.sh both|h16|skip|rel256|rel512|h1024|h1024pp [--past-stop] > /dev/null 2>&1 < /dev/null &
# commit-check: value: finishes the paid training at home; 10 to 16 h of our GPU at 150 W; no cheaper alternative without credit
set -euo pipefail
# --past-stop: only after somebody decided to go on although a stop rule had ended the run.
S=$1; PAST=${2:-}; [ -z "$PAST" ] || [ "$PAST" = --past-stop ] || { echo "unknown: $PAST"; exit 2; }
D=$HOME/agent-runs/kb64a-$S; cd "$(dirname "$0")"
exec >> "$D/run.out" 2>&1
date -u
if [ ! -s "$D/pin.json" ]; then     # the first time
    python3 kb64a_full_run.py adopt --shape "$S"
    python3 kb64a_full_run.py prepare --machine desktop --route full --shape "$S" > "$D/pin.part"; mv "$D/pin.part" "$D/pin.json"
fi
rc=0; python3 kb64a_full_run.py run --wait --pin "$D/pin.json" --pin-sha256 "$(sha256sum "$D/pin.json" | cut -d' ' -f1)" $PAST || rc=$?
echo "HOME_HALF_OVER rc $rc"; exit $rc
