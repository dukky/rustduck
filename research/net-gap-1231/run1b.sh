#!/bin/bash
# After run1.sh: our 1/10-scale net in today's search.
cd ~/netgap; for s in 1 101 201 301 401; do bash game.sh rd-tenth 10000 100 $s; done
