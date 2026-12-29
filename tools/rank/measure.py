"""Quick screen of nets by how well they order sibling moves (tactical-rank-1229).

measure.py DIR POS LAB [--judge FILE]  : DIR holds one NAME.txt per net, the output of the engine commands
  `childq POS` (lines "Q id v v ...": value of every move after its captures are resolved, mover's side) and
  `evalf VAL.fen` (lines "V v": static value, side to move). POS lines: "id|position|move:value ...", value = deep expected score.
Prints per net: ordering error (cost-weighted), control with shuffled moves, regret of the best-liked move, child loss, validation loss. Writes measures.json.
"""
import json, os, random, sys
import numpy as np

def sg(x): return 1 / (1 + np.exp(-x))

def load_pos(path):
    P = {}
    for l in open(path):
        i, _, m = l.rstrip('\n').split('|')
        P[i] = np.array([float(x.split(':')[1]) for x in m.split()])
    return P

def order_error(q, y):
    """Cost of the pairs ordered wrongly over the cost of all pairs (a tie counts half)."""
    dy = y[:, None] - y[None, :]; dq = q[:, None] - q[None, :]
    c = np.triu(np.abs(dy), 1); t = c.sum()
    if t == 0: return None
    return float((c * np.where(dq == 0, .5, (dq * dy < 0))).sum() / t)

def best_scale(v, t):
    f = lambda k: float(((sg(v * k) - t) ** 2).mean())
    lo, hi = 1e-4, 2e-2; g = .618
    for _ in range(40):
        a, b = hi - g * (hi - lo), lo + g * (hi - lo)
        if f(a) < f(b): hi = b
        else: lo = a
    return f((lo + hi) / 2), (lo + hi) / 2

def main():
    d, pos, lab = sys.argv[1:4]; P = load_pos(pos)
    if '--judge' in sys.argv: P = load_pos(sys.argv[sys.argv.index('--judge') + 1])
    L = np.array([l.split() for l in open(lab)], float)
    s = np.where(L[:, 2] == 1, -1, 1); tgt = .5 * (.5 + (L[:, 1] / 2 - .5) * s) + .5 * sg(L[:, 0] * s / 400)
    rng = np.random.default_rng(1); shuf = {i: rng.permutation(len(y)) for i, y in P.items()}
    out = {}
    for f in sorted(os.listdir(d)):
        if not f.endswith('.txt') or not os.path.exists(f'{d}/{f[:-4]}.done'): continue
        Q = {}; V = []
        for l in open(f'{d}/{f}'):
            if l[0] == 'Q' and l[1] == ' ': w = l.split(); Q[w[1]] = np.clip(np.array(w[2:], float), -3000, 3000)
            elif l[0] == 'V' and l[1] == ' ': V.append(float(l[2:]))
        ids = [i for i in P if i in Q and len(P[i]) > 1]
        oe = {i: order_error(Q[i], P[i]) for i in ids}; oe = {i: v for i, v in oe.items() if v is not None}
        sh = np.mean([order_error(Q[i], P[i][shuf[i]]) for i in oe])
        rg = np.mean([P[i].max() - P[i][np.argmax(Q[i])] for i in ids])
        cl, k = best_scale(np.concatenate([Q[i] for i in ids]), np.concatenate([P[i] for i in ids]))
        soft = np.mean([(np.abs(P[i][:, None] - P[i][None, :]) * sg(-k * (Q[i][:, None] - Q[i][None, :]) * np.sign(P[i][:, None] - P[i][None, :]))).sum() / np.abs(P[i][:, None] - P[i][None, :]).sum() for i in oe])
        vl, _ = best_scale(np.array(V), tgt) if len(V) == len(tgt) else (float('nan'), 0)
        out[f[:-4]] = dict(order=100 * np.mean(list(oe.values())), shuffled=100 * sh, regret=100 * rg, child=1000 * cl, soft=100 * soft, val=1000 * vl, per={i: v for i, v in oe.items()})
        o = out[f[:-4]]; print(f'{f[:-4]:28s} order {o["order"]:.3f} shuffled {o["shuffled"]:.2f} regret {o["regret"]:.3f} soft {o["soft"]:.3f} child {o["child"]:.3f} val {o["val"]:.4f}', flush=True)
    json.dump(out, open('measures.json', 'w'))
main()
