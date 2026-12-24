"""Load the rows of lmr_signals_play.py into one table (numpy + pandas)."""
import glob, re
import numpy as np, pandas as pd

COLS = """ply depth idx r raw cut pv ttpv improving check exempt qh ch alpha best first se raw_se corr_se child
prior opp_prior ttkind ttb ttd tts cb cd cs cm counter killer reply_hist replies legal n_first n_late sib slow quick
research raised from_att to_att from_lesser to_lesser see mover parent_r prev_tact null_parent excluded men clock
nodes killers""".split()


def load(prefix, all_arms=False):
    parts = []
    for f in sorted(glob.glob(prefix + ".*.[wb]")):
        g = int(re.search(r"\.(\d+)\.", f)[1])
        s, a, mply = [], {}, 0
        for l in open(f):
            t = l.split()
            if t[0] == "M" and len(t) == 2:
                mply = int(t[1])
            elif t[0] == "S" and len(t) == 3 + len(COLS):
                s.append([int(t[1]), g, mply] + [int(x) for x in t[2:]])
            elif t[0] == "A" and len(t) == 7:
                a.setdefault(int(t[1]), {})[int(t[2])] = [int(x) for x in t[3:]]
        rows = []
        for x in s:
            arms, r = a.get(x[0], {}), x[4 + 3]
            full, red, less, more = (arms.get(k, [np.nan] * 4) for k in (0, r, r - 1, r + 1))
            rows.append(x + full + red[:3] + less[:3] + more[:3] + [ord(f[-1])] +
                        ([arms.get(k, [np.nan] * 4)[j] for j in (0, 1) for k in range(12)] if all_arms else []))
        parts.append(pd.DataFrame(rows, columns=["id", "game", "mply", "rate"] + COLS +
                                  ["f_s", "f_n", "f_stop", "f_deep", "r_s", "r_n", "r_stop", "l_s", "l_n", "l_stop",
                                   "m_s", "m_n", "m_stop", "side"] +
                                  ([f"{c}{k}" for c in "sn" for k in range(12)] if all_arms else [])).astype(np.float64))
    d = pd.concat(parts, ignore_index=True)
    d["cs"] = -d.cs  # the row has the child's view; everything else is the mover's
    return d[d.f_s.notna() & d.r_s.notna() & (d.f_stop == 0) & (d.r_stop == 0)].reset_index(drop=True)
