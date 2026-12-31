#!/usr/bin/env python3
"""A net file with rows for pawn pairs that nobody trained: the embedded net, its relation rows, and pairs of zeros
(same evaluations: the time they take) or of random values (checks). Run from the repository root.

    python3 scripts/diag/pawn-pairs/make_net.py OUT [--most N] [--set near|files] [--trainer]

OUT is one file for EvalFile or `make EVALFILE=`; with --trainer the trainer's two files, OUT and OUT.rel."""
import argparse, array, os, random, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
import net_pack
KB, HIDDEN = 64, 1024

ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--most", type=int, default=0)
ap.add_argument("--set", choices=("near", "files"), default="near")
ap.add_argument("--trainer", action="store_true")
a = ap.parse_args()
net = open("net/nnue.bin", "rb").read()
rel = net_pack.rows_to_trainer(open("net/rel.bin", "rb").read(), net)
rng = random.Random(1)
n = net_pack.PAIR_ROWS[a.set] * 512
rel += array.array("h", (rng.randint(-a.most, a.most) for _ in range(n)) if a.most else bytes(2 * n)).tobytes()
if a.trainer:
    # The plain form: the trainer takes a compact net only without relations.
    assert net[:4] == net_pack.MAGIC and not any(net[5:8])
    n = 8 + KB * 768 * HIDDEN
    ft = array.array("h", (v << net[4] for v in array.array("b", net[8:n])))
    open(a.out, "wb").write(ft.tobytes() + net[n:])
    open(a.out + ".rel", "wb").write(rel)
else:
    open(a.out, "wb").write(net + net_pack.rows_to_engine(rel, net))
