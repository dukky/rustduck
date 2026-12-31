"""toyplant.py LIB LIST STEPS RATE: the planted effect of run.py without noise, from the same kind of start: a pieces-only net, whose own values are the target, plus the plant. Share of the
plant each arm finds on held-out boards (1 = all). Accumulator 128, batches of 2,048: an eighth of the night's."""
import sys, time, numpy as np, torch, net as N
torch.set_num_threads(2); steps, top = int(sys.argv[3]), float(sys.argv[4]); SZ = dict(H=128, D=32, K=64); P = [l.split()[1] for l in open(sys.argv[2])]
f = N.Feed(sys.argv[1], P, 1 << 20, 3, 4, 4.0); test = [N.Batch(f.next(10000), 'cpu') for _ in range(3)]; w = N.Net('r0', **SZ); o = N.adam(w)
for i in range(1000): b = N.Batch(f.next(2048), 'cpu'); N.step(w, o, [b], [b.target], N.rate(i, 1000, 1e-3, 5e-4))
def tgt(b):
    with torch.no_grad(): return torch.sigmoid(w(b)) + .05 * N.planted(b, 2)
M = {k: N.Net(k, **SZ) for k in ('r1', 'mix', 'r2')}; O = {}
for k, n in M.items(): n.load_state_dict(w.state_dict(), strict=False); O[k] = N.adam(n)
T = [tgt(b) for b in test]; var = torch.cat([.05 * N.planted(b, 2) for b in test]).var().item()
for i in range(steps):
    b = N.Batch(f.next(2048), 'cpu'); t = tgt(b)
    for k, n in M.items(): N.step(n, O[k], [b], [t], N.rate(i, steps, top))
    if (i + 1) % (steps // 6) == 0:
        with torch.no_grad(): s = {k: 1 - np.mean([((torch.sigmoid(n(b)) - t) ** 2).mean().item() for b, t in zip(test, T)]) / var for k, n in M.items()}
        print(f'PLANT TOY {i + 1}/{steps} rate {top}: ' + ' '.join(f'{k} {v:.3f}' for k, v in s.items()) + f'; r2 ahead by {s["r2"] - max(s["r1"], s["mix"]):.3f}', flush=True)
