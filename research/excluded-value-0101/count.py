"""Step 1. count.py NPZ: what the moves after a failed first move cost, nested work once; intervals over games."""
import sys, numpy as np
from rows import COLS
z = np.load(sys.argv[1]); r, tot = z["r"], z["tot"]; C = {c: r[:, i] for i, c in enumerate(COLS)}; G = len(set(tot[:, 0]))
NO = -2147483648
SP = 10**8; off = ((C["game"] * 2 + C["side"]) * 1000 + C["go"]) * SP
st = off + C["start"]; en = st + C["rest"]; order = np.lexsort((-en, st))
nodes = np.bincount(tot[:, 0], tot[:, 3], G); rng = np.random.default_rng(1); boot = rng.integers(0, G, (2000, G))
def union(m):
    o = order[m[order]]
    if not len(o): return np.zeros(G)
    s, e = st[o], en[o]; p = np.maximum.accumulate(np.concatenate([[0], e[:-1]]))
    return np.bincount(C["game"][o], np.maximum(0, e - np.maximum(s, p)), G)
def ci(a, b):
    x = a[boot].sum(1) / b[boot].sum(1); return f"{100*a.sum()/b.sum():5.1f}% [{100*np.quantile(x,.025):.1f}, {100*np.quantile(x,.975):.1f}]"
d, low = C["depth"], C["widx"] < 0
D = d >= 3; V = D & (C["v2"] <= 0); V0 = D & (C["v0"] <= 0)
def line(name, m):
    hop = m & V; n = m.sum()
    if n < 50: return
    dis = m & V & ~low; miss = m & low & ~V
    print(f"{name:34s} parents {n:8d}  another wins: live {100*(~low[m]).mean():5.1f}%  +0 {100*(~V0[m]).mean():5.1f}%  +2 {100*(~V[m]).mean():5.1f}%  "
          f"live missed {100*miss.sum()/max(1,(m&~V).sum()):4.0f}% of those, false cut {100*dis.sum()/n:4.1f}% | verified hopeless rest, alone: {ci(union(hop), nodes)}  live {ci(union(m&low), nodes)}")
if __name__ == "__main__":
    print(f"games {G} searches {len(tot)} nodes {nodes.sum():.0f} parents {len(d)}, depth 3+ {D.sum()}")
    for nm, m in (("every depth, live failures", low), ("depth 3+, live failures", low & D), ("depth 3+, excluded search +0", V0), ("depth 3+, VERIFIED (S)", V), ("depth 3+, verified, also +0 and live", V & V0 & low)):
        print(f"{nm:40s} {ci(union(m), nodes)}")
    ps = np.bincount(C["game"], C["rest"] * V, G); print("sum without removing nesting", ci(ps, nodes))
    line("depth 3+", D)
    for a in range(3, 9): line(f"depth {a}", d == a)
    line("depth 9-10", (d > 8) & (d < 11)); line("depth 11+", d > 10); line("depth 3-8", D & (d < 9))
    for v, n in ((1, "expected cut"), (0, "expected all")):
        k = D & (C["cut"] == v); line(n, k)
        for a, b in ((3, 4), (5, 6), (7, 8), (9, 99)): line(f"  {n}, depth {a}-{b}", k & (d >= a) & (d <= b))
    line("table move", D & (C["stage"] == 0)); line("no table move first", D & (C["stage"] != 0))
    for i, n in enumerate(("table move", "good capture", "killer or counter", "quiet", "bad capture")): line("first: " + n, D & (C["stage"] == i))
    line("inside a singular verification", D & (C["inside"] == 1)); line("after a null move", D & (C["nullprev"] == 1))
    m = D & (C["w2"] >= 0)
    print(f"\nsample searched move by move: {m.sum()} parents")
    for nm, a, b in (("+0", C["v0"] > 0, C["w0"] > 0), ("+2", C["v2"] > 0, C["w2"] > 0)):
        a, b = a[m], b[m]; print(nm, f"excluded says none: single moves agree {100*(~b[~a]).mean():.1f}%; excluded says some: agree {100*b[a].mean():.1f}%; some wins by single moves {100*b.mean():.1f}%")
    print("first move itself wins: +0 %.1f%%  +2 %.1f%%" % tuple(100 * (C[k][m] > 0).mean() for k in ("f0", "f2")))
    w = C["w2"][m]; nm = C["nmoves"][m]
    print("winners at +2 (others): " + "  ".join(f"{n} {100*x.mean():.1f}%" for n, x in (("0", w == 0), ("1", w == 1), ("2-3", (w > 1) & (w < 4)), ("4-9", (w > 3) & (w < 10)), ("10+", w > 9))))
    for lo, hi, n in ((0, 0, "0"), (1, 1, "1"), (2, 3, "2-3"), (4, 9, "4-9"), (10, 999, "10+")):
        k = m & (C["w2"] >= lo) & (C["w2"] <= hi)
        if k.sum() < 20: continue
        cutk = k & ~low; wi = C["widx"][cutk]
        print(f"  {n:4s} winners: {k.sum():6d} parents, live cuts {100*(~low[k]).mean():.0f}%, winner is searched move 2: {100*(wi==1).mean():.0f}%, 3: {100*(wi==2).mean():.0f}%, 4-6: {100*((wi>2)&(wi<6)).mean():.0f}%, later {100*(wi>5).mean():.0f}%; nodes wasted before it / its own "
              f"{C['wbefore'][cutk].mean():.0f} / {(C['rest']-C['wbefore'])[cutk].mean():.0f}; first move's nodes {(C['start']-C['entry'])[k].mean():.0f}; cut nodes expected {100*C['cut'][k].mean():.0f}%; median eval-alpha {np.median(C['se'][k]):.0f}")
    k = D & ~low; print("nodes spent between the first failure and the winner, where a later move wins:", ci(np.bincount(C["game"][k], C["wbefore"][k], G), nodes), "(nested counted more than once)")
    k2 = st.copy(); en2 = st + C["wbefore"]
    global_en = en.copy(); en[:] = en2; print("  nested once:", ci(union(k), nodes)); en[:] = global_en
