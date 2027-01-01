"""Parents logged by src/excl.rs -> one npz. rows.py OUT LOG..."""
import sys, numpy as np
COLS = ("go entry start depth ply cut inside stage first se corr hist cont improving ttpv ext sing tb td ts nmoves caps bestsee besthist "
        "hung occ nullprev clock alpha v0 v2 w0 w2 f0 f2 rest widx wstage wbefore game side").split()
if __name__ == "__main__":
    rows, tot = [], []
    for gi, f in enumerate(sys.argv[2:]):
        side, r = 0, []
        for l in open(f):
            if l[0] == "P": r.append(" ".join(l.split()[1:40]) + f" {gi} {side}")
            elif l[0] == "X": side = 1
            elif l[0] == "G": t = l.split(); tot.append((gi, side, int(t[1]), int(t[2])))
        rows.append(np.array([x.split() for x in r], dtype=np.int64)); del r
    np.savez(sys.argv[1], r=np.concatenate(rows), tot=np.array(tot))
