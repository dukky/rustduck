"""toy.py LIB DATAFILE STEPS [ARM...]: known effects on real boards and nothing else to learn: which arm finds which (share of the variance explained on boards not trained on). CPU, small nets."""
import sys, time, numpy as np, torch, net as N
torch.set_num_threads(2); lib, path, steps = sys.argv[1], sys.argv[2], int(sys.argv[3]); H = 64; arms = sys.argv[4:] or N.ARMS
f = N.Feed(lib, [path], 1 << 20, 1, 4); test = N.Batch(f.next(20000), 'cpu')
for order in map(int, __import__("os").environ.get("ORDERS", "1 2 3").split()):
    r = {}
    for arm in arms:
        torch.manual_seed(0); g = N.Feed(lib, [path], 1 << 18, 5, 4); n = N.Net(arm, H=H, D=32, K=32); op = N.adam(n); t0 = time.time(); tg = lambda b: torch.sigmoid(.5 * N.planted(b, order))
        for i in range(steps): b = N.Batch(g.next(1024), 'cpu'); N.step(n, op, [b], [tg(b)], N.rate(i, steps, 3e-3))
        with torch.no_grad(): t = tg(test); r[arm] = 1 - (((torch.sigmoid(n(test)) - t) ** 2).mean() / t.var()).item()
        g.free()
    print(f'TOY {order}: ' + '  '.join(f'{k} {v:.3f}' for k, v in r.items()), flush=True)
