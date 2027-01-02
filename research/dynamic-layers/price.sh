#!/bin/bash
# price.sh ROUNDS MODE...: on a server, in ~/dynprice: processor time of the shared form in the engine (branch dynamic-price-0102), OpenBench worker off meanwhile. Log: price.log
cd ~/dynprice || exit 1
back() { sudo systemctl start ob-worker; }; trap back EXIT; trap 'exit 130' INT TERM HUP
pgrep -x nnue-trainer > /dev/null && { echo "FAILED: a trainer runs" >> price.log; exit 1; }
sudo systemctl stop ob-worker; sleep 5
R=$1; shift; date -u >> price.log; python3 src/research/dynprice/price.py tgt/release/rustduck 30000 "$R" 1 0 "$@" >> price.log 2>&1; echo "ended $?" >> price.log
