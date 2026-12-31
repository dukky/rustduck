"""run.py OUTDIR [--hours 8] [--cpu --tiny]: the whole night in one process; README.md says why. Order: card against CPU; planted effect; seed 1 of all six arms side by side on the
same batches; seed 2 (other start, other order of the data) of the four that decide. All arms of a seed take the same batches in the same steps, so a comparison never rests on the data an arm happened to see."""
import argparse, json, os, queue, sys, threading, time
import numpy as np, torch
import net as N, analyse
ap = argparse.ArgumentParser(); A = ap.add_argument
A('out'); A('--data', required=True); A('--lib', required=True); A('--keep', required=True); A('--val', nargs='*', default=[]); A('--hours', type=float, default=8); A('--cpu', action='store_true'); A('--tiny', action='store_true')
A('--steps', type=int, default=0); A('--buffer', type=int, default=1 << 26); A('--stop-after', type=int, default=0); A('--only', default='')
a = ap.parse_args(); dev = 'cpu' if a.cpu else 'cuda'; T0 = time.time(); BN = 512 if a.tiny else 16384; PARTS = [2]
SZ = dict(H=64, D=16, K=32) if a.tiny else dict(H=512, D=128, K=256)
G1, G2, FLOOR = ('r0', 'r1', 'r2', 'mix', 'r3', 'code8'), ('r1', 'r2', 'mix', 'code8'), (2000 if a.tiny else 150_000_000)
def say(*x): print(time.strftime('%FT%TZ', time.gmtime()), *x, flush=True)
def die(m): say('FAILED:', m); sys.exit(1)
sync = (lambda: None) if a.cpu else torch.cuda.synchronize
torch.backends.cuda.matmul.allow_tf32 = False
J = np.load(a.out + '/judged.npz'); jr = J['recs']; VR = [np.fromfile(f, np.uint8).reshape(-1, 32) for f in a.val]
leave = np.concatenate([jr] + VR); paths = [l.split()[1] for l in open(a.data) if l.startswith('--data')]
assert not any('val' in os.path.basename(p) or 'mar' in os.path.basename(p) or 'ls910' in p for p in paths), 'a file that must not be trained on'
look = N.Feed(a.lib); take = 2000 if a.tiny else 100_000; VS = [v[np.linspace(0, len(v) - 1, take).astype(int)] for v in VR]
def batches(R): return [N.Batch(look.feats(R[i:i + 8192]), dev) for i in range(0, len(R), 8192)]
def values(net, B):
    with torch.no_grad(): return torch.cat([net(b) for b in B]).cpu().numpy().astype(np.float64)
def pin(v):
    if a.cpu: return v
    try: return torch.from_numpy(v).pin_memory().numpy()
    except RuntimeError: return v                       # only slower
def data(seed):
    """Batches made in a thread, a few ahead."""
    f = N.Feed(a.lib, paths, a.buffer, seed, 4, 4.0, leave); q = queue.Queue(4); stop = threading.Event()
    def work():
        try:
            while not stop.is_set():
                x = [{k: pin(v) for k, v in f.next(BN // PARTS[0]).items()} for _ in range(PARTS[0])]
                while not stop.is_set():
                    try: q.put(x, timeout=1); break
                    except queue.Full: pass
        except BaseException as e: q.put(e)
    t = threading.Thread(target=work, daemon=True); t.start()
    def get():
        x = q.get(timeout=1200)
        if isinstance(x, BaseException): raise x
        return x
    get.close = lambda: (stop.set(), t.join(), f.free()); get.feed = f; return get

# ---- 1. the card says what the CPU says, and how fast it is
def smoke():
    f = N.Feed(a.lib); R = jr[:256]
    for arm in N.ARMS:
        o = []
        for d, how in (('cpu', 'csr'), (dev, 'csr'), (dev, 'add')):
            N.HOW[0] = how; b = N.Batch(f.feats(R), d); t = torch.sigmoid(N.planted(b, 2)); n = N.Net(arm, dev=d, H=64, D=16, K=32); v = n(b); ((torch.sigmoid(v) - t) ** 2).mean().backward(); g = torch.cat([p.grad.cpu().view(-1) for p in n.parameters()])
            op = N.adam(n); L = [N.step(n, op, [b], [t], 1e-3).item() for _ in range(30)]; o.append((v.detach().cpu(), g, L))
        e = [((x[0] - o[0][0]).abs().max().item(), ((x[1] - o[0][1]).norm() / o[0][1].norm()).item(), abs(x[2][-1] / o[0][2][-1] - 1)) for x in o[1:]]
        say(f'card against CPU, {arm}: loss {o[0][2][0]:.5f} -> {o[0][2][-1]:.5f}; difference of values, gradient (relative), loss after 30 steps (relative): ' + '; '.join('%.1e %.1e %.1e' % x for x in e))
        if not (o[0][2][-1] < o[0][2][0] and all(x < 1e-4 and y < 1e-3 and z < .05 for x, y, z in e)): die('card and CPU differ')
def speed(get):
    """ms a step for each arm with the faster way to sum rows, and the memory all arms of seed 1 need together."""
    X = [get() for _ in range(4)]; best = None; most = kept = 0
    for how in ('csr', 'add'):
        N.HOW[0] = how; r = {}
        for arm in N.ARMS:
            try:
                if not a.cpu: torch.cuda.reset_peak_memory_stats()
                n = N.Net(arm, dev=dev, **SZ); op = N.adam(n); sync(); m = 3 if a.tiny else 12; own = 12 * sum(p.numel() for p in n.parameters())
                for i in range(m + 4):
                    if i == 4: sync(); t = time.time()
                    b = [N.Batch(x, dev) for x in X[i % 4]]; N.step(n, op, b, [x.target for x in b], 1e-4)
                sync(); r[arm] = (time.time() - t) / m * 1e3
                if how == 'csr': kept += own
                if not a.cpu: most = max(most, torch.cuda.max_memory_allocated() - own)
            except torch.OutOfMemoryError: r[arm] = float('inf')
            n = op = b = None
            if not a.cpu: torch.cuda.empty_cache()
        say(f'SPEED {how}: ' + ' '.join(f'{k} {v:.0f}' for k, v in r.items()) + ' ms a step')
        if best is None or sum(r.values()) < sum(best[1].values()): best = how, r
    N.HOW[0] = best[0]
    if not a.cpu:
        free = torch.cuda.mem_get_info()[0]; need = 1.15 * (kept + most); say(f'card memory: {need / 2 ** 30:.1f} GB wanted by the six arms together, {free / 2 ** 30:.1f} free')
        if need > free or max(best[1].values()) == float('inf'): return None
    return best[1]

# ---- 2. training of a group of arms in lockstep
def train(arms, seed, steps, get, tag, target=None, marks=(), ck=None, every=1800):
    nets = {k: N.Net(k, seed=seed, dev=dev, **SZ) for k in arms}; ops = {k: N.adam(n) for k, n in nets.items()}; i0 = 0; tl = {k: 0. for k in arms}; tc = time.time(); hist = []
    if ck and os.path.exists(ck):
        z = torch.load(ck, map_location=dev, weights_only=True)
        if z['steps'] == steps and z['arms'] == list(arms):
            i0 = z['i']; hist = z['hist']
            for k in arms: nets[k].load_state_dict(z['n'][k]); ops[k].load_state_dict(z['o'][k])
            for _ in range(i0): get()
            say(f'{tag}: goes on from step {i0}')
    JB = batches(jr) if marks else None; t0 = time.time()
    for i in range(i0, steps):
        b = [N.Batch(x, dev) for x in get()]; t = [target(x) if target else x.target for x in b]
        for k in arms: tl[k] = tl[k] + N.step(nets[k], ops[k], b, t, N.rate(i, steps))
        if (i + 1) % max(1, steps // 40) == 0:
            m = max(1, steps // 40); L = {k: float(v) / m for k, v in tl.items()}; tl = {k: 0. for k in arms}
            if not all(np.isfinite(v) and v < .2 for v in L.values()): die(f'{tag}: loss of an arm ran away: {L}')
            say(f'{tag} {i + 1}/{steps} {(i + 1) * BN / 1e6:.0f}M positions, train ' + ' '.join(f'{k} {v:.5f}' for k, v in L.items()) + f', ends in {(time.time() - t0) / (i + 1 - i0) * (steps - i - 1) / 60:.0f} min')
        if i + 1 in marks:
            e = {k: 1e3 * ((analyse.scaled(values(n, JB)[:len(J["t0"])], J['t0']) - J['t0']) ** 2).mean() for k, n in nets.items()}; hist.append([i + 1, e]); say(f'{tag} step {i + 1}: M0 error ' + ' '.join(f'{k} {v:.3f}' for k, v in e.items()))
            if 'r0' in e and i + 1 >= steps // 2 and e['r1'] > .97 * e['r0'] and not a.tiny: die('BROKEN: half way the relations have gained under 3%')
        if a.stop_after and i + 1 == a.stop_after and ck: save(ck, nets, ops, i + 1, steps, arms, hist); say('stopped for the test of going on'); sys.exit(9)
        if ck and time.time() - tc > every: save(ck, nets, ops, i + 1, steps, arms, hist); tc = time.time()
    return nets, hist
def save(ck, nets, ops, i, steps, arms, hist):
    try: torch.save(dict(i=i, steps=steps, arms=list(arms), hist=hist, n={k: n.state_dict() for k, n in nets.items()}, o={k: o.state_dict() for k, o in ops.items()}), ck + '.new'); os.replace(ck + '.new', ck)
    except OSError as e: say('no checkpoint:', e)

# ---- 3. the planted effect: every attacked piece that also guards one of its own shifts the target; only its two relations together tell
SHIFT = .05
def plant(steps):
    arms = ('r1', 'r2', 'mix'); it = {}
    for on in (0, 1):
        get = data(8); nets, _ = train(arms, 1, steps, get, f'plant {"with" if on else "without"}', (lambda b: b.target + SHIFT * N.planted(b, 2)) if on else None); get.close(); it[on] = {}
        for k, n in nets.items():
            e = []
            for b in VB: o = torch.sigmoid(n(b).detach()); e.append(((o - b.target - (SHIFT * N.planted(b, 2) if on else 0)) ** 2).cpu())
            it[on][k] = torch.cat(e).mean().item()
    P = torch.cat([SHIFT * N.planted(b, 2).cpu() for b in VB]); v = P.var().item(); sh = {k: 1 - (it[1][k] - it[0][k]) / v for k in arms}
    ok = sh['r2'] - max(sh['r1'], sh['mix']) >= .10
    say('planted effect (standard deviation %.4f): share found ' % v ** .5 + ', '.join(f'{k} {s:.2f}' for k, s in sh.items()) + (': FOUND, r2 at least 0.10 ahead' if ok else ': NOT FOUND, r2 is not 0.10 ahead'))
    if not a.tiny: json.dump(dict(ok=ok, share=sh, sd=v ** .5), open(a.out + '/plant.json', 'w'))
    return ok

# ---- 4. how often codes change from one move to the next
def churn(net):
    rows = rels = m = 0; used = np.zeros(8)
    for p in [x for x in paths if '/t80/' in x][:1] + [x for x in paths if '/local/' in x][-1:] or paths[-1:]:
        R = look.raw(p, 5, 2000 if a.tiny else 40000); B = batches(R); C = torch.cat([net.codes(b).argmax(1).view(2, -1).t() for b in B]).cpu().numpy(); f = look.feats(R); pt = f['pptr']; ep = f['eptr']
        for i in range(len(R) - 1):
            x, y = R[i], R[i + 1]; d = int.from_bytes(x[:8].tobytes(), 'little') ^ int.from_bytes(y[:8].tobytes(), 'little')
            if x[27] == y[27] or bin(d).count('1') > 3: continue
            s = [set(zip(f['psq'][w, pt[j]:pt[j + 1]].tolist(), C[pt[j]:pt[j + 1], w].tolist())) for j, w in ((i, 0), (i + 1, 1))]; e = [set(f['rel'][w, ep[j]:ep[j + 1]].tolist()) for j, w in ((i, 0), (i + 1, 1))]
            q = [{t[0] for t in z} for z in s]
            if len(q[0] ^ q[1]) > 4: continue            # the king changed wings: everything is built anew
            rows += len(s[0] ^ s[1]) - len(q[0] ^ q[1]); rels += len(e[0] ^ e[1]); m += 1
        used += np.bincount(C.reshape(-1), minlength=8)
    u = used / used.sum(); u = u[u > 0]
    return dict(rows=rows / max(1, m), rels=rels / max(1, m), pairs=m, used=float(np.exp(-(u * np.log(u)).sum())))

def group(arms, seed, steps, tag):
    get = data(seed); ck = f'{a.keep}/state-s{seed}.pt'
    nets, hist = train(arms, seed, steps, get, tag, marks={steps // 4, steps // 2, 3 * steps // 4}, ck=ck); c = get.feed.counts(); get.close(); say(f'{tag}: {c[0] / 1e6:.0f}M records read, {c[1]} judged or validation positions left out')
    JB = batches(jr)
    for k, n in nets.items():
        v = values(n, JB); np.savez(f'{a.out}/pred-{k}-s{seed}.npz', v=v); L = ' '.join(f'{((1 / (1 + np.exp(-values(n, batches(R)))) - look.feats(R)["target"]) ** 2).mean():.6f}' for R in VS); say(f'{tag} {k}: validation {L}; {sum(p.numel() for p in n.parameters()) / 1e6:.1f}M weights')
        try: torch.save({q: p.half() for q, p in n.state_dict().items()}, f'{a.keep}/{k}-s{seed}.pt')
        except OSError as e: say('net not kept:', e)
    if 'code8' in nets: c = churn(nets['code8']); say('codes:', c); json.dump(c, open(a.out + '/churn.json', 'w'))
    json.dump(hist, open(f'{a.out}/curve-s{seed}.json', 'w'))
    if os.path.exists(ck): os.unlink(ck)

torch.set_num_threads(2); smoke(); VB = batches(np.concatenate(VS)); ms = None
while ms is None:
    if PARTS[0] > 8: die('the six arms do not fit on the card')
    get = data(9); ms = speed(get); get.close()
    if ms is None: PARTS[0] *= 2; say(f'batches in {PARTS[0]} parts')
wall = lambda g: sum(ms[k] for k in g) * 1.06 + 4
if a.steps: steps = a.steps; ps = max(4, steps // 4)
else:
    left = a.hours * 3600 - 600; ps = 1500; pt = 2 * ps * wall(('r1', 'r2', 'mix')) / 1e3
    if pt > .08 * left: ps = int(ps * .08 * left / pt); pt = .08 * left
    fit = lambda: int((left - pt) * 1e3 / (wall(G1) + wall(G2)))
    steps = fit()
    if steps * BN < FLOOR: G1 = tuple(k for k in G1 if k != 'r3'); steps = fit(); say('r3 left out: too slow for the night')
    if steps * BN < FLOOR: die(f'only {steps * BN / 1e6:.0f}M positions an arm in {a.hours} h: too few to say anything')
    steps = min(steps, 1_200_000_000 // BN)
f = f'{a.out}/steps.json'
if os.path.exists(f): steps = json.load(open(f))
json.dump(steps, open(f, 'w'))
say(f'PLAN: {steps} steps of {BN} = {steps * BN / 1e6:.0f}M positions an arm; seed 1 {steps * wall(G1) / 3.6e6:.1f} h, seed 2 {steps * wall(G2) / 3.6e6:.1f} h, plant {ps} steps')
if not os.path.exists(a.out + '/plant.json'):
    if not plant(ps) and not a.tiny: die('the planted effect was not found: no verdict tonight, the card is free')
VB = None
have = lambda s, g: all(os.path.exists(f'{a.out}/pred-{k}-s{s}.npz') for k in g)
if not have(1, G1): group(G1, 1, steps, 'seed 1')
G, v = analyse.main(a.out, say)
hi = min(G['r2', 'r1'][2], G['r2', 'mix'][2])
if hi < 5 and not a.tiny: say('no second seed: even the upper end of the gain is under 5%')
elif (time.time() - T0 + steps * wall(G2) / 1e3) / 3600 > a.hours + 1.5: say('no second seed: no time left')
elif not have(2, G2): group(G2, 2, steps, 'seed 2'); analyse.main(a.out, say)
say('run.py done')
