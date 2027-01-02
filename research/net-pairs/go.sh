#!/bin/bash
# go.sh: started while ~/mem0102/mem2.sh already runs (after.sh sees to that, or the two would wait for each other). Waits until that script and every trainer have been gone for one minute
# (6 hours at most), then the queue inside wrap.sh, which stops and starts the worker once. ~/tabletree/run.sh waits for this script, so it is not waited for.
cd ~/netpairs; export TR=$HOME/netpairs/nnue-trainer6 T=8; quiet=0; end=$(( $(date +%s) + 21600 ))
while [ $quiet -lt 12 ]; do [ $(date +%s) -gt $end ] && { echo "gave up waiting"; exit 1; }; if pgrep -f "nnue-traine[r]" > /dev/null || pgrep -f "^(/bin/)?bash (.*/)?mem2\.sh" > /dev/null; then quiet=0; else quiet=$((quiet + 1)); fi; sleep 5; done
echo "$(date -u +%T) free, starting"; exec bash wrap.sh bash queue.sh 6
