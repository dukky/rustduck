"""Recorder logs -> one npz and the positions. rows.py OUT.npz OUT.fens KEEP LOG...: keeps a share KEEP of the rows (weights corrected)."""
import random, sys
import numpy as np
COLS = ("depth ply beta se corr raw margin improving gain parent ttpv cut tb td ts tm hist idx stage less null inside hung bestsee occ big clock "
        "v0 v2 n0 n2 live liven pdepth others othern plive").split()
if __name__ == "__main__":
    keep = float(sys.argv[3]); rng = random.Random(4); rows = []; nodes = []; f = open(sys.argv[2], "w")
    for g, name in enumerate(sys.argv[4:]):
        total = 0; r = []
        for l in open(name):
            if l[0] == "G": total += int(l[2:])
            elif rng.random() < keep:
                a, b = l.split(" | "); t = a.split()
                assert len(t) == len(COLS) + 2
                r.append([t[0] == "Q", g, round(int(t[1]) / keep)] + [int(x) for x in t[2:]]); f.write(b)
        rows.append(np.array(r, dtype=np.int32)); nodes.append(total)
    np.savez(sys.argv[1], r=np.concatenate(rows), nodes=np.array(nodes))
