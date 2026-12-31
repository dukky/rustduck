#!/bin/bash
# Plumstead, 10,000 nodes: controls first, then the ladder in rounds of 100 openings an arm.
cd ~/netgap
for s in 1 501; do for a in rd+self:1.1 rd+self:0.9 bin:new-1.1:old-1.1; do bash game.sh $a 10000 500 $s; done; bash game.sh bin:new-1.1:old-1.1 25000 500 $s; done
for s in 1 101 201 301 401; do for a in triumviratus-9.0 obsidian-16.0 plentychess-8.0.0 caissa-2.0 coda-0.9.5 reckless-0.9.0; do bash game.sh $a 10000 100 $s; done; done
