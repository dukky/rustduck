#!/bin/bash
# The large server, 6 hours at most: today's gap at 25,000 and 100,000 nodes, in rounds of 100 openings.
cd ~/netgap; bash game.sh bin:new-1.1:old-1.1 25000 500 1
for s in 1 101 201 301 401; do for a in triumviratus-9.0 coda-0.9.5; do bash game.sh $a 25000 100 $s; bash game.sh $a 100000 100 $s; done; done
