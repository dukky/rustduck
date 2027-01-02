#!/bin/bash
set -euo pipefail
r=research/expert-fit
mkdir -p tmp/fit
python3 -B "$r/hold.py"
python3 -B "$r/run.py" 8388608 1:base 1:lanes 1:pm-add 1:pm-cross 2:pm-cross 2:pm-add 2:lanes 2:base
echo DONE
