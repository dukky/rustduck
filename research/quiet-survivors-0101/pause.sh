#!/bin/bash
# stops my own games for the timing and lets them go on afterwards (fixed nodes, so a pause changes nothing)
cd ~/surv0101; L=$(for p in $(pgrep -x fastchess; pgrep -x lt; pgrep -x surv; pgrep -x survg); do [ "$(readlink /proc/$p/cwd)" = $HOME/surv0101 ] && echo $p; done)
trap 'kill -CONT $L' EXIT; kill -STOP $L; sleep 3; uptime; python3 timing.py 24; uptime
