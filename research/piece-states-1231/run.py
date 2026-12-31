"""run.py OUTDIR [--hours 8] [--cpu --tiny]: the whole night in one process; README.md says why. Order: card against CPU; planted effect; then the stages of PLAN, each
skipped if done. Arms of a stage train side by side; arms of one seed see the same batches in the same steps from the same start, in whatever stage, so a comparison never rests on the data an arm happened to see."""
import argparse, json, os, queue, sys, threading, time
import numpy as np, torch
import net as N, analyse
ap = argparse.ArgumentParser(); A = ap.add_argument
A('out'); A('--data', required=True); A('--lib', required=True); A('--keep', required=True); A('--val', nargs='*', default=[]); A('--hours', type=float, default=8); A('--cpu', action='store_true'); A('--tiny', action='store_true'); A('--mid', action='store_true')
A('--steps', type=int, default=0); A('--plant-steps', type=int, default=0); A('--buffer', type=int, default=1 << 26); A('--stop-after', type=int, default=0); A('--only', default='')
a = ap.parse_args(); dev = 'cpu' if a.cpu else 'cuda'; T0 = time.time(); BN = 512 if a.tiny else 2048 if a.mid else 16384; PARTS = [2]
SZ = dict(H=64, D=16, K=32) if a.tiny else dict(H=128, D=32, K=64) if a.mid else dict(H=512, D=128, K=256)
PLAN = [(1, ('r0', 'r1', 'mix', 'r2')), (1, ('small',)), (1, ('code8',)), (2, ('r1', 'mix', 'r2')), (2, ('small',)), (2, ('code8',)), (1, ('r3',))]; FLOOR = 150_000_000
def say(*x): print(time.strftime('%FT%TZ', time.gmtime()), *x, flush=True)
def die(m): say('FAILED:', m); sys.exit(1)
sync = (lambda: None) if a.cpu else torch.cuda.synchronize
torch.backends.cuda.matmul.allow_tf32 = False
J = np.load(a.out + '/judged.npz'); jr = J['recs']; VR = [np.fromfile(f, np.uint8).reshape(-1, 32) for f in a.val]
leave = np.concatenate([jr] + VR); paths = [l.split()[1] for l in open(a.data) if l.startswith('--data')]
assert not any('val' in os.path.basename(p) or 'mar' in os.path.basename(p) or 'ls910' in p for p in paths), 'a file that must not be trained on'
look = N.Feed(a.lib); take = 2000 if a.tiny else 300_000; VS = [v[np.linspace(0, len(v) - 1, take).astype(int)] for v in VR]
def each(R): return (N.Batch(look.feats(R[i:i + 8192]), dev) for i in range(0, len(R), 8192))
def batches(R): return list(each(R))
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
                if how == 'csr' and arm in PLAN[0][1]: kept += own
                if not a.cpu: most = max(most, torch.cuda.max_memory_allocated() - own)
            except torch.OutOfMemoryError: r[arm] = float('inf')
            n = op = b = None
            if not a.cpu: torch.cuda.empty_cache()
        say(f'SPEED {how}: ' + ' '.join(f'{k} {v:.0f}' for k, v in r.items()) + ' ms a step')
        if best is None or sum(r.values()) < sum(best[1].values()): best = how, r
    N.HOW[0] = best[0]
    if not a.cpu:
        free = torch.cuda.mem_get_info()[0]; need = 1.15 * (kept + most); say(f'card memory: {need / 2 ** 30:.1f} GB wanted by the four arms of the first stage, {free / 2 ** 30:.1f} free')
        if need > free or max(best[1].values()) == float('inf'): return None
    return best[1]

# ---- 2. training of a group of arms in lockstep
WARM = {}
def warm(seed, steps):
    """The start of all arms of a seed: a net of pieces only, trained on data of its own. From nothing, relations first make a net worse (their many rows learn at once), and the
    test would measure how fast that passes. The production nets with relations start the same way."""
    f = f'{a.keep}/warm-s{seed}.pt'
    if seed in WARM: return WARM[seed]
    if not os.path.exists(f):
        get = data(seed + 100); n, _ = train(('r0',), seed, steps // 3, get, f'warm start {seed}', rates=(1e-3, 5e-4)); get.close(); WARM[seed] = {k: v.cpu() for k, v in n['r0'].state_dict().items()}
        try: torch.save(WARM[seed], f + '.new'); os.replace(f + '.new', f)
        except (OSError, RuntimeError) as e: say('warm start not kept:', e)
    else: WARM[seed] = torch.load(f, map_location='cpu', weights_only=True)
    return WARM[seed]
def train(arms, seed, steps, get, tag, target=None, marks=(), ck=None, every=1800, start=None, rates=(5e-4, 1e-5)):
    nets = {k: N.Net(k, seed=seed, dev=dev, **SZ) for k in arms}
    if start: assert all(not n.load_state_dict(start, strict=False).unexpected_keys for n in nets.values())
    ops = {k: N.adam(n) for k, n in nets.items()}; i0 = 0; tl = {k: 0. for k in arms}; tc = time.time(); hist = []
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
        for k in arms: tl[k] = tl[k] + N.step(nets[k], ops[k], b, t, N.rate(i, steps, *rates))
        if (i + 1) % max(1, steps // 40) == 0:
            m = max(1, steps // 40); L = {k: float(v) / m for k, v in tl.items()}; tl = {k: 0. for k in arms}
            if not all(np.isfinite(v) and v < .2 for v in L.values()): die(f'{tag}: loss of an arm ran away: {L}')
            say(f'{tag} {i + 1}/{steps} {(i + 1) * BN / 1e6:.0f}M positions, train ' + ' '.join(f'{k} {v:.5f}' for k, v in L.items()) + f', ends in {(time.time() - t0) / (i + 1 - i0) * (steps - i - 1) / 60:.0f} min')
        if i + 1 in marks:
            e = {k: 1e3 * float(((analyse.scaled(values(n, JB)[:len(J["t0"])], J['t0']) - J['t0']) ** 2).mean()) for k, n in nets.items()}; hist.append([i + 1, e]); say(f'{tag} step {i + 1}: M0 error ' + ' '.join(f'{k} {v:.3f}' for k, v in e.items()))
            if 'r0' in e and steps // 2 <= i + 1 < steps and e['r1'] > e['r0'] and not (a.tiny or a.mid): die('BROKEN: half way the relations have gained nothing')
        if a.stop_after and i + 1 == a.stop_after and ck: save(ck, nets, ops, i + 1, steps, arms, hist); say('stopped for the test of going on'); sys.exit(9)
        if ck and time.time() - tc > every: save(ck, nets, ops, i + 1, steps, arms, hist); tc = time.time()
    return nets, hist
def save(ck, nets, ops, i, steps, arms, hist):
    try: torch.save(dict(i=i, steps=steps, arms=list(arms), hist=hist, n={k: n.state_dict() for k, n in nets.items()}, o={k: o.state_dict() for k, o in ops.items()}), ck + '.new'); os.replace(ck + '.new', ck)
    except (OSError, RuntimeError) as e: say('no checkpoint:', e)

# ---- 3. the planted effect: every attacked piece that also guards one of its own shifts the target; only its two relations together tell
SHIFT = .05; PLANT = 6000                              # 1,500 steps were too few to find it in rehearsal
def plant(steps, start):
    arms = ('r1', 'r2', 'mix'); it = {}
    for on in (0, 1):
        get = data(8); nets, _ = train(arms, 1, steps, get, f'plant {"with" if on else "without"}', (lambda b: b.target + SHIFT * N.planted(b, 2)) if on else None, start=start, rates=(1e-3, 1e-5)); get.close(); it[on] = {}
        for k, n in nets.items():
            e = []
            for b in each(VB): o = torch.sigmoid(n(b).detach()); e.append(((o - b.target - (SHIFT * N.planted(b, 2) if on else 0)) ** 2).cpu())
            it[on][k] = torch.cat(e).mean().item()
    P = torch.cat([SHIFT * N.planted(b, 2).cpu() for b in each(VB)]); v = P.var().item(); sh = {k: 1 - (it[1][k] - it[0][k]) / v for k in arms}
    ok = sh['r2'] - max(sh['r1'], sh['mix']) >= .10
    say('planted effect (standard deviation %.4f): share found ' % v ** .5 + ', '.join(f'{k} {s:.2f}' for k, s in sh.items()) + (': FOUND, r2 at least 0.10 ahead' if ok else ': NOT FOUND, r2 is not 0.10 ahead'))
    if not a.tiny: json.dump(dict(ok=ok, share=sh, sd=v ** .5), open(a.out + '/plant.json', 'w'))
    return ok

# ---- 4. how often codes change from one move to the next
def churn(net):
    """Per move and view, in stored games: relations and touched pieces that change, and with a code8 net its rows."""
    rows = rels = m = tou = 0; KM = N.KMAP['cpu'].numpy(); used = np.zeros(8)
    for p in [x for x in paths if '/t80/' in x][:1] + [x for x in paths if '/local/' in x][-1:] or paths[-1:]:
        R = look.raw(p, 5, 2000 if a.tiny else 40000); B = batches(R); f = look.feats(R); C = torch.cat([net.codes(b).argmax(1).view(2, -1).t() for b in B]).detach().cpu().numpy() if net else np.zeros((f['psq'].shape[1], 2), int); pt = f['pptr']; ep = f['eptr']
        for i in range(len(R) - 1):
            x, y = R[i], R[i + 1]; d = int.from_bytes(x[:8].tobytes(), 'little') ^ int.from_bytes(y[:8].tobytes(), 'little')
            if x[27] == y[27] or bin(d).count('1') > 3: continue
            s = [set(zip(f['psq'][w, pt[j]:pt[j + 1]].tolist(), C[pt[j]:pt[j + 1], w].tolist())) for j, w in ((i, 0), (i + 1, 1))]; e = [set(f['rel'][w, ep[j]:ep[j + 1]].tolist()) for j, w in ((i, 0), (i + 1, 1))]
            q = [{t[0] for t in z} for z in s]
            if len(q[0] ^ q[1]) > 4: continue            # the king changed wings: everything is built anew
            sig = []
            for j, w in ((i, 0), (i + 1, 1)):
                z = {int(p): [int(r)] for p, r in zip(range(pt[j], pt[j + 1]), f['psq'][w, pt[j]:pt[j + 1]])}
                for g in range(ep[j], ep[j + 1]): t = int(KM[f['rel'][w, g]]); z[int(f['ea'][g])].append(t); z[int(f['ev'][g])].append(-t - 1)
                sig.append({(v[0], *sorted(v[1:])) for v in z.values()})
            tou += len(sig[1] - sig[0]); rows += len(s[0] ^ s[1]) - len(q[0] ^ q[1]); rels += len(e[0] ^ e[1]); m += 1
        used += np.bincount(C.reshape(-1), minlength=8)
    u = used / used.sum(); u = u[u > 0]
    r = dict(touched=tou / max(1, m), rels=rels / max(1, m), pairs=m)
    if net: r.update(rows=rows / max(1, m), used=float(np.exp(-(u * np.log(u)).sum())))
    return r

def group(arms, seed, steps, tag):
    get = data(seed); ck = f'{a.keep}/state-{arms[-1]}-s{seed}.pt'
    nets, hist = train(arms, seed, steps, get, tag, marks={steps // 4, steps // 2, 3 * steps // 4, steps}, ck=ck, start=warm(seed, steps)); c = get.feed.counts(); get.close(); say(f'{tag}: {c[0] / 1e6:.0f}M records read, {c[1]} judged or validation positions left out')
    JB = batches(jr)
    for k, n in nets.items():
        v = values(n, JB); e = [(1 / (1 + np.exp(-values(n, each(R)))) - look.feats(R)['target']) ** 2 for R in VS]; f = f'{a.out}/pred-{k}-s{seed}.npz'; np.savez(f + '.tmp.npz', v=v, e=np.concatenate(e).astype(np.float32)); os.replace(f + '.tmp.npz', f)
        say(f'{tag} {k}: validation {" ".join(f"{x.mean():.6f}" for x in e)} (own g13, own g19, Lc0); {sum(p.numel() for p in n.parameters()) / 1e6:.1f}M weights')
        try: torch.save({q: p.half() for q, p in n.state_dict().items()}, f'{a.keep}/{k}-s{seed}.pt')
        except (OSError, RuntimeError) as e: say('net not kept:', e)
    if 'code8' in nets: c = churn(nets['code8']); say('codes:', c); json.dump(c, open(a.out + '/churn.json', 'w'))
    json.dump(hist, open(f'{a.out}/curve-{arms[-1]}-s{seed}.json', 'w'))
    if os.path.exists(ck): os.unlink(ck)

torch.set_num_threads(2); smoke(); VB = np.concatenate([v[::3] for v in VS]); ms = None
while ms is None:
    if PARTS[0] > 8: die('the six arms do not fit on the card')
    get = data(9); ms = speed(get); get.close()
    if ms is None: PARTS[0] *= 2; say(f'batches in {PARTS[0]} parts')
wall = lambda g: sum(ms[k] for k in g) * 1.06 + 4
f = f'{a.out}/steps.json'
ps = a.plant_steps or (max(4, a.steps // 4) if a.steps else PLANT); left = a.hours * 3600 - 600; pt = 2 * ps * wall(('r1', 'r2', 'mix')) / 1e3
if not a.steps and pt > .2 * left: say('the planted effect takes more than a fifth of the night')
if os.path.exists(f): steps = json.load(open(f))
elif a.steps: steps = a.steps
else:
    one = sum(wall(g) for _, g in PLAN if g != ('r3',)) + 2 / 3 * wall(('r0',)); steps = min(int((left - pt) * 1e3 / one), 1_200_000_000 // BN)
    if steps * BN < FLOOR:
        # too slow for all: the first seed whole, the second another night
        steps = int((left - pt) * 1e3 / (sum(wall(g) for s, g in PLAN if s == 1 and g != ('r3',)) + wall(('r0',)) / 3)); say('slower than hoped: steps set for the first seed only, the second is for another night')
        if steps * BN < FLOOR: die(f'only {steps * BN / 1e6:.0f}M positions an arm in {a.hours} h: too few to say anything')
json.dump(steps, open(f, 'w')); hrs = lambda g: steps * wall(g) / 3.6e6
say(f'PLAN: {steps} steps of {BN} = {steps * BN / 1e6:.0f}M positions an arm; hours: ' + ', '.join(f's{s} {"+".join(g)} {hrs(g):.2f}' for s, g in PLAN) + f'; plant {ps} steps')
if not os.path.exists(a.out + '/plant.json'):
    plant(ps, warm(1, steps))
    if a.only == 'plant': sys.exit(0)
if not os.path.exists(a.out + '/churn.json'): c = churn(None); say('a move changes:', c); json.dump(c, open(a.out + '/churn.json', 'w'))
if a.only == 'seed1': PLAN = PLAN[:3]
G = None
for n, (seed, arms) in enumerate(PLAN):
    if all(os.path.exists(f'{a.out}/pred-{k}-s{seed}.npz') for k in arms): continue
    if G is None and n: G, _ = analyse.main(a.out, say)
    if n and not (a.tiny or a.mid) and min(G['r2', 'r1'][2], G['r2', 'mix'][2]) < 5 and not analyse.growing(analyse.curves(a.out), 'r2'):
        # r2 is out; small is trained all the same, and goes on to a second seed (with what it is compared to) if it can still reach its own bar
        s = G.get(('small', 'r1')); hope = s is None or s[2] >= 7 or analyse.growing(analyse.curves(a.out), 'small')
        if not (arms == ('small',) and hope or s and hope and seed == 2 and 'r1' in arms): say(f'not trained, even the upper end of the gain of r2 is under 5%: seed {seed} ' + ' '.join(arms)); continue
    if n and (time.time() - T0) / 3600 + hrs(arms) > a.hours + .5: say(f'left for a second night: seed {seed} ' + ' '.join(arms)); continue
    group(arms, seed, steps, f'seed {seed}'); G, _ = analyse.main(a.out, say)
v = analyse.main(a.out, lambda *x: None)[1]
if v and v.startswith('NO VERDICT') and not a.tiny: say('the planted effect once more, twice as long'); plant(2 * ps, warm(1, steps)); analyse.main(a.out, say)
say('run.py done')
