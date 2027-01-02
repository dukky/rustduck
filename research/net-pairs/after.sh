#!/bin/bash
# after.sh: starts go.sh once mem2.sh has really begun (its log says "free:"). Its name is none that the others wait for.
for i in $(seq 2160); do grep -q "^free:" ~/mem0102/mem2.log && pgrep -f "^(/bin/)?bash (.*/)?mem2\.sh" > /dev/null && { echo "$(date -u +%T) mem2.sh has begun"; cd ~/netpairs && exec bash go.sh; }; sleep 5; done; echo "gave up: mem2.sh never began"
