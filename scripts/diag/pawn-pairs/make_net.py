#!/usr/bin/env python3
"""A net file with rows for pawn pairs that nobody trained: the embedded net, its relation rows, and pairs of zeros
(same evaluations: the time they take) or of random values (checks); with --xray N also rows for triples through one blocker, random up to N (0: zeros). Run from the
repository root.

    python3 scripts/diag/pawn-pairs/make_net.py OUT [--most N] [--set near|files|none] [--cols N] [--xray N [--xray-cols N]] [--files N [--files-side left|right]] [--trainer]

OUT is one file for EvalFile or `make EVALFILE=`; with --trainer the trainer's two files, OUT and OUT.rel."""
import argparse, array, os, random, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
import net_pack
KB, HIDDEN = 64, 1024

ap = argparse.ArgumentParser()
ap.add_argument("out")
ap.add_argument("--most", type=int, default=0)
ap.add_argument("--direct", action="store_true", help="rows for the head's first layer instead (--pawns-direct), up to N / 8192; with --trainer, a third file OUT.thr")
ap.add_argument("--cols", type=int, default=256, help="how many of the 256 columns of each half that pairs can feed have values (--pair-cols)")
ap.add_argument("--set", choices=("near", "files", "none"), default="near")
ap.add_argument("--trainer", action="store_true")
ap.add_argument("--xray", type=int, metavar="N", help="rows for triples through one blocker, up to N")
ap.add_argument("--xray-cols", type=int, default=256, help="how many of the relations' 256 columns of each half they have values on")
ap.add_argument("--files", type=int, metavar="N", help="rows for the facts of files, up to N")
ap.add_argument("--pieces", type=int, metavar="N", help="with --files: rows for the facts of pieces behind them, up to N")
ap.add_argument("--piece-cols", type=int, default=32, help="how many columns of each half the facts of pieces feed")
ap.add_argument("--files-side", choices=("left", "right"), default="left", help="the trainer's --hot-side: on the relations' columns, or behind the first --cols of the others")
a = ap.parse_args()
net = open("net/nnue.bin", "rb").read()
# The relations' alone: the embedded net may have been made here.
rel = net_pack.rows_to_trainer(open("net/rel.bin", "rb").read(), net)[: 2 * 512 * net_pack.REL_ROWS]
rng = random.Random(1)
n = net_pack.DIRECT_BYTES // 2 if a.direct else net_pack.PAIR_ROWS.get(a.set, 0) * 512
# The trainer rounds the first layer's weights to 1/64: 128 of 8,192.
unit = 128 if a.direct else 1
new = array.array("h", (unit * rng.randint(-a.most // unit, a.most // unit) if a.direct or i % 256 < a.cols else 0 for i in range(n)) if a.most else bytes(2 * n)).tobytes()
if a.xray is not None:
    assert not a.direct
    few, size = random.Random(2), net_pack.XRAY_ROWS * 512
    rel += array.array("h", (few.randint(-a.xray, a.xray) if i % 256 < a.xray_cols else 0 for i in range(size)) if a.xray else bytes(2 * size)).tobytes()
if not a.direct:
    rel += new
if a.files is not None:
    assert not a.direct and (a.files_side == "left" or a.set != "none" and a.cols < 256)
    third, first = random.Random(3), a.cols if a.files_side == "right" else 0
    rel += array.array("h", (third.randint(-a.files, a.files) if a.files and i % 256 >= first else 0 for i in range(net_pack.FILE_ROWS * 512))).tobytes()
    if a.pieces is not None:
        fourth = random.Random(4)
        rel += array.array("h", (fourth.randint(-a.pieces, a.pieces) if a.pieces and first <= i % 256 < first + a.piece_cols else 0 for i in range(net_pack.PIECE_ROWS * 512))).tobytes()
if a.trainer:
    # The plain form: the trainer takes a compact net only without relations.
    assert net[:4] == net_pack.MAGIC and not any(net[5:8])
    n = 8 + KB * 768 * HIDDEN
    ft = array.array("h", (v << net[4] for v in array.array("b", net[8:n])))
    open(a.out, "wb").write(ft.tobytes() + net[n:])
    open(a.out + ".rel", "wb").write(rel)
    if a.direct:
        t = bytearray(2 * 16 * net_pack.THREAT_ROWS)
        t[net_pack.DIRECT_AT : net_pack.DIRECT_AT + len(new)] = new
        open(a.out + ".thr", "wb").write(t)
else:
    open(a.out, "wb").write(net + net_pack.rows_to_engine(rel, net, new if a.direct else b"", 256 if a.direct or a.set == "none" else a.cols, a.xray_cols, a.files_side if a.files is not None else None))
