"""toy.py: a small net learns the value of a wide random net, with and without a term for the decision 'value over threshold'. What is gained in decisions, what is lost in value, and when does the real threshold beat a shuffled one?
Cases: `blind` whether a threshold lies near cannot be seen in the position; `seen` it can (near where x0 > 0); `tells` the threshold knows something of the truth that the net does not.
Arms: V value; T value + regret at the real threshold; S the same, thresholds swapped among positions of like value (distance kept); W value, weighted by the bell at the real threshold. Fresh samples every step, so nothing is overfitted."""
import numpy as np
D, K, B, STEPS = 16, 96, 1024, 12000; sd = .25
def teacher(r):
    A = r.normal(size=(D, K)) / np.sqrt(D) * 2; b = r.normal(size=K); c = r.normal(size=K) / np.sqrt(K) * 1.6; return lambda x: np.tanh(x @ A + b) @ c
def draw(r, g, case, n):
    x = r.normal(size=(n, D)); y = g(x); y = y - MU; lab = y + sd * r.normal(size=n); near = np.exp(r.normal(size=n) * .8) * .15; far = np.exp(r.normal(size=n) * .5) * 1.5
    w = {'blind': r.random(n) < .5, 'seen': x[:, 0] > 0, 'tells': r.random(n) < .5}[case]
    base = y * .7 + .3 * r.normal(size=n) * .5 if case != 'tells' else y + .1 * r.normal(size=n)      # where the search puts its bound: about the value
    t = base + np.where(w, near, far) * np.where(r.random(n) < .5, 1, -1); return x, y, lab, t
def net(r, m): return [r.normal(size=(D, m)) / np.sqrt(D), r.normal(size=m) * .5, np.zeros(m), np.zeros(1)]
def fwd(p, x): h = np.tanh(x @ p[0] + p[1]); return h @ p[2] + p[3][0], h
def run(seed, case, m, arm, mu=1., s=.15):
    r = np.random.default_rng(seed); g = teacher(r); global MU; MU = 0.; MU = g(r.normal(size=(20000, D))).mean(); p = net(r, m); M = [np.zeros_like(q) for q in p]; V = [np.zeros_like(q) for q in p]
    for i in range(STEPS):
        x, y, lab, t = draw(r, g, case, B); o, h = fwd(p, x)
        if arm == 'S':      # swap among like values: same rank block of the net's own value, distance to the value kept
            k = np.argsort(o); d = (t - o)[k]; q = np.concatenate([b + r.permutation(64) for b in range(0, B, 64)]); t = t.copy(); t[k] = o[k] + d[q]
        bell = np.exp(-.5 * ((o - t) / s) ** 2); e = 2 * (o - lab); pull = mu * .4 / s
        if arm in 'TS' and i > STEPS // 4: e = e - pull * (lab - t) * bell
        if arm == 'W' and i > STEPS // 4: e = e * (1 + pull / 2 * bell)
        e /= B; dh = np.outer(e, p[2]) * (1 - h * h); G = [x.T @ dh, dh.sum(0), h.T @ e, np.array([e.sum()])]; lr = 3e-3 * .5 * (1 + np.cos(np.pi * i / STEPS)) + 1e-5
        for q, a, v, d in zip(p, M, V, G): a += .1 * (d - a); v += .001 * (d * d - v); q -= lr * a / (np.sqrt(v / (1 - .999 ** (i + 1))) + 1e-8) / (1 - .9 ** (i + 1))
    x, y, lab, t = draw(np.random.default_rng(seed + 999), g, case, 200000); o = fwd(p, x)[0]; return ((o - y) ** 2).mean(), (abs(y - t) * ((o >= t) != (y >= t))).mean(), y.var()
if __name__ == '__main__':
    for case in ('blind', 'seen', 'tells'):
        for m in (6, 16, 48):
            R = {a: np.array([run(s, case, m, a) for s in range(4)]) for a in 'VTSW'}; v = R['V']
            print(f"{case:6s} {m:3d} units, value explained {100 * (1 - (v[:, 0] / v[:, 2]).mean()):.0f}%: " + '; '.join(f"{a} regret {100 * (1 - R[a][:, 1] / v[:, 1]).mean():+.1f} +-{200 * (1 - R[a][:, 1] / v[:, 1]).std() / np.sqrt(3):.1f}%, value error {100 * (R[a][:, 0] / v[:, 0] - 1).mean():+.1f}%" for a in 'TSW'), flush=True)
