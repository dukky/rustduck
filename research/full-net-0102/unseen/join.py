"""join.py SCRIPTS NET OUT: the trainer's net and its .rel as the one file that OpenBench and EVALFILE= take."""
import sys
sys.path.insert(0, sys.argv[1])
import net_pack
net = open(sys.argv[2], "rb").read()
open(sys.argv[3], "wb").write(net + net_pack.rows_to_engine(open(sys.argv[2] + ".rel", "rb").read(), net))
