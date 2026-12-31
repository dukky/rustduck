#!/usr/bin/env python3
"""Where their static values are nearer to the judges than ours, by kind of position: where.py NET ... Share of all positions, our error, theirs less ours in % of ours there [95% by game], share of the whole difference."""
import chess, multiprocessing as mp, numpy as np, os, sys
from score import load, sig, fit, judge_scale, boot
V = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 0}
def f(fen):
    b = chess.Board(fen); w = b.turn; r = {}
    P = {c: b.pieces(1, c) for c in (True, False)}; n = {c: {t: len(b.pieces(t, c)) for t in range(1, 6)} for c in (True, False)}
    ph = sum(n[c][2] + n[c][3] + 2 * n[c][4] + 4 * n[c][5] for c in n); r["phase"] = "18-24" if ph >= 18 else "8-17" if ph >= 8 else "0-7"
    q = (n[True][5] > 0) + (n[False][5] > 0); r["queens"] = str(q)
    m = abs(sum(V[t] * (n[True][t] - n[False][t]) for t in V if t < 6)); r["material apart"] = "0" if m == 0 else "1" if m == 1 else "2" if m == 2 else "3+"
    r["same pieces"] = "same" if all(n[True][t] == n[False][t] for t in range(2, 6)) else "different"
    def passed(c):
        k = 0
        for s in P[c]:
            fl, rk = chess.square_file(s), chess.square_rank(s)
            if not any(abs(chess.square_file(t) - fl) <= 1 and (chess.square_rank(t) > rk if c else chess.square_rank(t) < rk) for t in P[not c]): k += 1
        return k
    k = passed(True) + passed(False); r["passed pawns"] = "0" if k == 0 else "1" if k == 1 else "2+"
    def weak(c):
        fs = [chess.square_file(s) for s in P[c]]; return sum(1 for x in fs if fs.count(x) > 1) + sum(1 for x in fs if x - 1 not in fs and x + 1 not in fs)
    k = weak(True) + weak(False); r["doubled, isolated"] = "0-1" if k < 2 else "2-3" if k < 4 else "4+"
    k = sum(1 for s in P[True] if chess.square_rank(s) < 7 and b.piece_at(s + 8) == chess.Piece(1, False)); r["blocked pawn pairs"] = "0-1" if k < 2 else "2-3" if k < 4 else "4+"
    k = len(P[True]) + len(P[False]); r["pawns"] = "0-6" if k < 7 else "7-11" if k < 12 else "12-16"
    def ring(c):
        ks = b.king(c); z = chess.SquareSet(chess.BB_KING_ATTACKS[ks]) | chess.SquareSet([ks]); a = set()
        for s in z: a |= {x for x in b.attackers(not c, s) if b.piece_type_at(x) not in (1, 6)}
        return len(a)
    k = max(ring(True), ring(False)); r["pieces on a king's ring"] = "0-1" if k < 2 else "2" if k == 2 else "3+"
    a, d = b.king(True), b.king(False); r["castled"] = "opposite wings" if (chess.square_file(a) < 3) != (chess.square_file(d) < 3) and ph >= 12 else "other"
    h = 0
    for c in (True, False):
        for s in chess.SquareSet(b.occupied_co[c]):
            t = b.piece_type_at(s)
            if t in (1, 6): continue
            at = b.attackers(not c, s)
            if at and (not b.attackers(c, s) or min(V[b.piece_type_at(x)] or 99 for x in at) < V[t]): h += 1
    r["pieces hanging"] = str(min(h, 2)) + ("+" if h > 1 else "")
    k = sum(b.is_pinned(c, s) for c in (True, False) for s in chess.SquareSet(b.occupied_co[c])); r["pinned men"] = "0" if k == 0 else "1" if k == 1 else "2+"
    return r
if __name__ == "__main__":
    KJ = judge_scale(); BASE = os.environ.get("BASE", "rd")  # whose error the others are compared with
    for p in ("lc0", "games"):
        d = load(p); T = (sig(d["a"], KJ[0]) + sig(d["b"], KJ[1])) / 2; Q = d["kind"] == "Q"; E = {}
        for e in [BASE] + sys.argv[1:]:
            v = np.array([float(x) for x in open(f"st/{p}/{e}").read().split()]); v *= 100 if np.abs(v).mean() < 20 else 1; x = np.empty(len(T))
            for h in (0, 1): m = Q & (d["half"] != h); i = d["half"] == h; x[i] = sig(v[i], fit(v[m], T[m]))
            E[e] = 1e4 * (x - T) ** 2
        with mp.Pool(int(os.environ.get("K", 4))) as pool: R = pool.map(f, d["fen"], chunksize=500)
        for i, r in enumerate(R):
            r["quiet"] = "quiet" if Q[i] else "good capture there"; t = abs(T[i] - .5); r["judges' value"] = ".4-.6" if t <= .1 else ".2-.8 rest" if t <= .3 else "decided"
        print(f"\n## {p}\n| kind | | share | our error | " + " | ".join(sys.argv[1:]) + " |\n|" + "---|" * (4 + len(sys.argv) - 1))
        for k in R[0]:
            col = np.array([r[k] for r in R]); base = Q if k != "quiet" else np.ones(len(T), bool)
            for g in sorted(set(col)):
                m = (col == g) & base; o = E[BASE][m].mean(); c = []
                if m.sum() < 100: continue
                for e in sys.argv[1:]:
                    x = E[e] - E[BASE]; lo, hi = boot(x[m], d["game"][m]); c.append(f"{100 * x[m].mean() / o:+.0f}% [{100 * lo / o:+.0f}, {100 * hi / o:+.0f}] {100 * x[m].sum() / x[base].sum():.0f}%")
                print(f"| {k} | {g} | {100 * m.sum() / base.sum():.0f}% | {o:.0f} | " + " | ".join(c) + " |")
