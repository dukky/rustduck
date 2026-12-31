#!/usr/bin/env python3
"""join.py NET OUT: the trainer's NET and NET.rel in one file as `MixFile` takes it, the net's weights as they are
(words: those of rel512c do not all fit a byte), the relation rows in the engine's form."""
import sys
sys.path.insert(0, "scripts")
import net_pack
net, rows = net_pack.read_net(sys.argv[1])
open(sys.argv[2], "wb").write(net + net_pack.rows_to_engine(rows, net))
