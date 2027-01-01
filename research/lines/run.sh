#!/bin/bash
# run.sh ROUNDS NAMES...: price.py on the one processor this shell may use (agent-runs/speed/slot.sh)
cd "$(dirname "$0")"; exec python3 price.py $1 $(taskset -pc $$ | sed "s/.*: //") "${@:2}"
