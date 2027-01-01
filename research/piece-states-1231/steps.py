"""steps.py DEVICE OUT.json CASE...   single steps of full-size arms on full batches, seed and data fixed, so that the CPU and the card can be compared step by step (1 January: the card test ended
because r3's loss went from 0.075 to 0.217 in its second step). Run from ~/agent-runs/piece-states. CASE = ARM:START:RATE:STEPS[:PLANT]
  START  cold = the random start; warm = a pieces-only net after 200 steps of the night's warm start (made once on the CPU, steps-warm.pt)
  RATE   test = the 12-step schedule of the card test (no warm-up, full rate at once); night = the first steps of the night's schedule of 32,000 steps (rate grows over 320); plant = those of the plant's 6,000 (60)"""
import json, os, sys, time; import numpy as np, torch, net as N
dev, out, cases = sys.argv[1], sys.argv[2], sys.argv[3:]; torch.set_num_threads(2); torch.backends.cuda.matmul.allow_tf32 = False; H = os.path.expanduser('~/')
P = [l.split()[1] for l in open(H + 'agent-runs/net-data/arms/control')]; V = [np.fromfile(H + 'rustduck-data/' + f, np.uint8).reshape(-1, 32) for f in ('val-g13.bin', 'val-g19.bin', 't80/val-t80-mar.bin')]
leave = np.concatenate([np.load('judged.npz')['recs']] + V); BN = 16384; R = json.load(open(out)) if os.path.exists(out) else {}
def feed(seed, skip): f = N.Feed('tgt/release/libfeed.so', P, 1_000_000, seed, 4, 4.0, leave); [f.next(BN) for _ in range(skip)]; return f
WARM = 200
def warm():
    if dev != 'cpu' and not os.path.exists('steps-warm.pt'): sys.exit('no warm start from the CPU run')
    if not os.path.exists('steps-warm.pt'):
        f = feed(101, 0); n = N.Net('r0', dev='cpu'); o = N.adam(n)
        for i in range(WARM):
            b = N.Batch(f.next(BN), 'cpu'); l = N.step(n, o, [b], [b.target], N.rate(i, 4000, 1e-3, 5e-4))
            if i % 50 == 49: print(f'warm {i + 1} {l.item():.5f}', flush=True)
        torch.save(n.state_dict(), 'steps-warm.pt')
    return torch.load('steps-warm.pt', map_location=dev, weights_only=True)
RATE = dict(test=lambda i: N.rate(i, 12), night=lambda i: N.rate(i, 32000), plant=lambda i: N.rate(i, 6000, 1e-3))
for c in cases:
    arm, start, rt, n, *pl = c.split(':'); c = ':'.join([arm, start, rt, *pl]); net = N.Net(arm, dev=dev); t0 = time.time()
    if start == 'warm': net.load_state_dict(warm(), strict=False)
    op = N.adam(net); f = feed(9, 4); L = []                 # the card test had taken 4 batches before r3
    for i in range(int(n)):
        b = N.Batch(f.next(BN), dev); t = b.target + .05 * N.planted(b, 2) if pl else b.target; L.append(N.step(net, op, [b], [t], RATE[rt](i)))
        if dev == 'cpu' and i % 20 == 19: print(c, i + 1, f'{L[-1].item():.5f}', f'{(time.time() - t0) / (i + 1):.1f} s a step', flush=True)
    L = [float(x) for x in L]; R.setdefault(c, {})[dev] = L; json.dump(R, open(out, 'w')); s = lambda x: ' '.join(f'{v:.4f}' for v in x)
    print(f'{c} on {dev}, {(time.time() - t0) / len(L) * 1e3:.0f} ms a step: first {s(L[:12])}; last {s(L[-4:])}; largest {max(L):.4f}', flush=True)
    if not all(np.isfinite(L)): sys.exit('not a number')
    o = R[c].get('cpu') if dev != 'cpu' else None
    if o: m = min(len(o), len(L)); d = [abs(x / y - 1) for x, y in zip(L[:m], o[:m])]; print(f'  against the CPU, {m} steps: largest relative difference {max(d):.1e}, in the first 12 {max(d[:12]):.1e}', flush=True)
    if o and max(d) > .05: sys.exit('the card leaves the CPU by more than 5%')
    if dev != 'cpu' and not o: sys.exit('no CPU run to compare with')
