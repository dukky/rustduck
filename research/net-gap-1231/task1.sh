#!/bin/bash
cd ~/netgap; python3 pos.py || exit 1
for p in lc0 games; do python3 static.py pos/$p.fen st/$p rd plentychess-8.0.0 obsidian-16.0 triumviratus-9.0 triumviratus-8.1 triumviratus-8.0 triumviratus-7.0 triumviratus-6.0 gaia-4.5.2 gaia-4.4.4 gaia-4.3.0 gaia-4.2.6 coda-0.9.5 coda-0.9.4 coda-0.9.3 coda-0.9.2 reckless-0.9.0 integral-8 caissa-2.0 viridithas-20 viridithas-19 stockfish-19; done
python3 static.py pos/lc0.fen st/lc0 stockfish-18
