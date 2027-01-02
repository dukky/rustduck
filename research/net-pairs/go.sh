#!/bin/bash
# go.sh: waits until no other trainer has run here for three minutes, and the tree agent's run.sh is gone (12 hours at most), then the queue inside wrap.sh, which stops and starts the worker once
cd ~/netpairs; export TR=$HOME/netpairs/nnue-trainer6 T=8; quiet=0; end=$(( $(date +%s) + 43200 ))
while [ $quiet -lt 18 ]; do [ $(date +%s) -gt $end ] && { echo "gave up waiting"; exit 1; }; if pgrep -f "nnue-trainer[0-9]* (train|eval)" > /dev/null || pgrep -f "tabletree/run.sh|^bash run.sh" > /dev/null; then quiet=0; else quiet=$((quiet + 1)); fi; sleep 10; done
echo "$(date -u +%T) free, starting"; exec bash wrap.sh bash queue.sh 14
