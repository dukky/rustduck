"""run.py OUTDIR [--hours 8] [--cpu --tiny]: the whole night in one process; README.md says why. Order: card against CPU; planted effect; then the arms of PLAN one after another, each
skipped if done. Arms of one seed see the same batches in the same steps from the same start, so a comparison never rests on the data an arm happened to see."""
import argparse, gc, json, os, queue, sys, threading, time
import numpy as np, torch
import net as N, analyse
ap = argparse.ArgumentParser(); A = ap.add_argument
A('out'); A('--data', required=True); A('--lib', required=True); A('--keep', required=True); A('--val', nargs='*', default=[]); A('--hours', type=float, default=8); A('--cpu', action='store_true'); A('--tiny', action='store_true'); A('--mid', action='store_true')
A('--steps', type=int, default=0); A('--plant-steps', type=int, default=0); A('--buffer', type=int, default=1 << 26); A('--stop-after', type=int, default=0); A('--only', default='')
a = ap.parse_args(); dev = 'cpu' if a.cpu else 'cuda'; T0 = time.time(); BN = 512 if a.tiny else 2048 if a.mid else 16384; PARTS = {k: 1 for k in N.ARMS}
SZ = dict(H=64, D=16, K=32) if a.tiny else dict(H=128, D=32, K=64) if a.mid else dict(H=512, D=128, K=256)
PLAN = [(1, k) for k in ('r0', 'r1', 'mix', 'r2', 'small', 'code8')] + [(2, k) for k in ('r1', 'mix', 'r2', 'small', 'code8')] + [(1, 'r3')]; FLOOR = 150_000_000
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
def data(seed, parts=1):
    """Batches made in a thread, a few ahead: (arrays, records) in equal parts. The records and their order depend on the seed alone, never on the parts or the arm."""
    f = N.Feed(a.lib, paths, a.buffer, seed, 4, 4.0, leave); q = queue.Queue(4); stop = threading.Event()
    def work():
        try:
            while not stop.is_set():
                x = [f.next(BN // parts, raw=True) for _ in range(parts)]; x = [{k: pin(v) for k, v in y.items()} for y, _ in x], [r for _, r in x]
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
def halves(x): R = [r for y in x[1] for r in (y[:len(y) // 2], y[len(y) // 2:])]; return [look.feats(r) for r in R], R
def clean():
    """Gives back what nobody holds; the card's free memory after it, in GB."""
    gc.collect()
    if a.cpu: return float('inf')
    torch.cuda.empty_cache(); return torch.cuda.mem_get_info()[0] / 2 ** 30
def held(): return 0. if a.cpu else torch.cuda.memory_allocated() / 2 ** 30          # what this program holds; the card's free memory also moves with Windows and is only logged
FAKE = os.environ.get('PIECE_FAKE_OOM', '').split(':')         # ARM:STEP, for the rehearsal
def one_step(net, op, x, target, lr, i=-1):
    """One step; if the card is full, the same batch again in twice as many parts, and so from then on (PARTS)."""
    arm = net.arm
    while True:
        while len(x[0]) < PARTS[arm]: x = halves(x)
        try:
            if FAKE == [arm, str(i)] and len(x[0]) == 1: raise torch.OutOfMemoryError('made up')
            b = [N.Batch(y, dev) for y in x[0]]; return N.step(net, op, b, [target(y) if target else y.target for y in b], lr)
        except torch.OutOfMemoryError: pass
        b = None; op.zero_grad(set_to_none=True); PARTS[arm] = 2 * len(x[0]); say(f'{arm}: the card is full, batches in {PARTS[arm]} parts from now on, {clean():.1f} GB free')
        if PARTS[arm] > 16: die(f'{arm} does not fit on the card')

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
def speed(get, m=12):
    """ms a step for each arm alone on the card, and in how many parts its batches must come: at most 80% of the free memory at the peak."""
    X = [get() for _ in range(4)]; r = {}; N.HOW[0] = 'csr'                     # index_add_ took twice as long for every arm on this card
    for arm in N.ARMS:
        while True:
            free = clean(); had = held(); n = N.Net(arm, dev=dev, **SZ); op = N.adam(n); peak = 0.
            if not a.cpu: torch.cuda.reset_peak_memory_stats()
            for i in range(m + 4):
                if i == 4: sync(); t = time.time()
                one_step(n, op, X[i % 4], None, 1e-4)
            sync(); r[arm] = (time.time() - t) / m * 1e3
            if not a.cpu: peak = torch.cuda.max_memory_allocated() / 2 ** 30
            n = op = None; after = clean(); say(f'SPEED {arm}: {r[arm]:.0f} ms a step in {PARTS[arm]} part(s); card: {free:.1f} GB free before, {peak:.1f} used at the peak, {after:.1f} free after, {had:.2f} -> {held():.2f} held by us')
            if held() > had + .1 : die('memory is not given back')
            if peak <= .8 * free: break
            PARTS[arm] *= 2
            if PARTS[arm] > 16: die(f'{arm} does not fit on the card')
    return r

# ---- 2. training
WARM = {}
def warm(seed, steps):
    """The start of all arms of a seed: a net of pieces only, trained on data of its own. From nothing, relations first make a net worse (their many rows learn at once), and the
    test would measure how fast that passes. The production nets with relations start the same way."""
    f = f'{a.keep}/warm-s{seed}.pt'
    if seed in WARM: return WARM[seed]
    if not os.path.exists(f):
        get = data(seed + 100, PARTS['r0']); n, _ = train('r0', seed, steps // 3, get, f'warm start {seed}', rates=(1e-3, 5e-4)); get.close(); WARM[seed] = {k: v.cpu() for k, v in n.state_dict().items()}
        try: torch.save(WARM[seed], f + '.new'); os.replace(f + '.new', f)
        except (OSError, RuntimeError) as e: say('warm start not kept:', e)
    else: WARM[seed] = torch.load(f, map_location='cpu', weights_only=True)
    return WARM[seed]
def train(arm, seed, steps, get, tag, target=None, marks=(), ck=None, every=1800, start=None, rates=(5e-4, 1e-5), guard=True):
    clean(); net = N.Net(arm, seed=seed, dev=dev, **SZ)
    if start: assert not net.load_state_dict(start, strict=False).unexpected_keys
    op = N.adam(net); i0 = 0; tl = 0.; tc = time.time(); hist = []; m = max(1, steps // 40)
    if ck and os.path.exists(ck):
        z = torch.load(ck, map_location='cpu', weights_only=True)
        if z['steps'] == steps and z['arm'] == arm:
            i0 = z['i']; hist = z['hist']; net.load_state_dict(z['n']); op.load_state_dict(z['o'])
            for _ in range(i0): get()
            say(f'{tag}: goes on from step {i0}')
        z = None
    t0 = time.time()
    for i in range(i0, steps):
        tl = tl + one_step(net, op, get(), target, N.rate(i, steps, *rates), i)
        if (i + 1) % m == 0:
            l = float(tl) / m; tl = 0.
            # guard=False only in memory(): 12 steps from a random start at full rate at once overshoot, on the CPU as on the card (0.075, 0.217, 0.168 ... 0.106)
            if not (np.isfinite(l) and (l < .2 or not guard)): die(f'{tag}: the loss ran away: {l}')
            say(f'{tag} {i + 1}/{steps} {(i + 1) * BN / 1e6:.0f}M positions, train {l:.5f}, ends in {(time.time() - t0) / (i + 1 - i0) * (steps - i - 1) / 60:.0f} min')
        if i + 1 in marks:
            e = 1e3 * float(((analyse.scaled(values(net, each(jr))[:len(J['t0'])], J['t0']) - J['t0']) ** 2).mean()); hist.append([i + 1, {arm: e}]); say(f'{tag} step {i + 1}: M0 error {e:.3f}')
            f = f'{a.out}/curve-r0-s1.json'
            if arm == 'r1' and seed == 1 and steps // 2 <= i + 1 < steps and os.path.exists(f) and e > dict(json.load(open(f)))[i + 1]['r0'] and not (a.tiny or a.mid): die('BROKEN: half way or later the relations have gained nothing over pieces alone')
        if a.stop_after and i + 1 == a.stop_after and ck and arm == 'r2': save(ck, net, op, i + 1, steps, hist); say('stopped for the test of going on'); sys.exit(9)
        if ck and time.time() - tc > every: save(ck, net, op, i + 1, steps, hist); tc = time.time()
    return net, hist
def save(ck, net, op, i, steps, hist):
    try: torch.save(dict(i=i, steps=steps, arm=net.arm, hist=hist, n=net.state_dict(), o=op.state_dict()), ck + '.new'); os.replace(ck + '.new', ck)
    except (OSError, RuntimeError) as e: say('no checkpoint:', e)

# ---- 3. the planted effect: every attacked piece that also guards one of its own shifts the target; only its two relations together tell
SHIFT = .05; PLANT = 6000                              # 1,500 steps were too few to find it in rehearsal
def plant(steps, start):
    arms = ('r1', 'mix', 'r2'); it = {0: {}, 1: {}}; f = f'{a.out}/plant-parts-{steps}.json'
    if os.path.exists(f): it = {int(k): v for k, v in json.load(open(f)).items()}
    for k in arms:
        for on in (0, 1):
            if k in it[on]: continue
            get = data(8, PARTS[k]); n, _ = train(k, 1, steps, get, f'plant {"with" if on else "without"} {k}', (lambda b: b.target + SHIFT * N.planted(b, 2)) if on else None, start=start, rates=(1e-3, 1e-5)); get.close(); e = []
            for b in each(VB): o = torch.sigmoid(n(b).detach()); e.append(((o - b.target - (SHIFT * N.planted(b, 2) if on else 0)) ** 2).cpu())
            it[on][k] = torch.cat(e).mean().item(); n = None; json.dump(it, open(f, 'w'))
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
        R = look.raw(p, 5, 2000 if a.tiny else 40000); f = look.feats(R); C = torch.cat([net.codes(b).detach().argmax(1).view(2, -1).t() for b in each(R)]).cpu().numpy() if net else np.zeros((f['psq'].shape[1], 2), int); pt = f['pptr']; ep = f['eptr']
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

def group(arm, seed, steps):
    tag = f'seed {seed} {arm}'; ck = f'{a.keep}/state-{arm}-s{seed}.pt'; st = warm(seed, steps); get = data(seed, PARTS[arm])
    n, hist = train(arm, seed, steps, get, tag, marks={steps // 4, steps // 2, 3 * steps // 4, steps}, ck=ck, start=st); c = get.feed.counts(); get.close()
    json.dump(hist, open(f'{a.out}/curve-{arm}-s{seed}.json', 'w'))
    if arm == 'code8': x = churn(n); say('codes:', x); json.dump(x, open(a.out + '/churn.json', 'w'))
    v = values(n, each(jr)); e = [(1 / (1 + np.exp(-values(n, each(R)))) - look.feats(R)['target']) ** 2 for R in VS]; f = f'{a.out}/pred-{arm}-s{seed}.npz'; np.savez(f + '.tmp.npz', v=v, e=np.concatenate(e).astype(np.float32)); os.replace(f + '.tmp.npz', f)
    say(f'{tag}: validation {" ".join(f"{x.mean():.6f}" for x in e)} (own g13, own g19, Lc0); {sum(p.numel() for p in n.parameters()) / 1e6:.1f}M weights; {c[0] / 1e6:.0f}M records read, {c[1]} judged or validation positions left out')
    try: torch.save({q: p.half() for q, p in n.state_dict().items()}, f'{a.keep}/{arm}-s{seed}.pt')
    except (OSError, RuntimeError) as e: say('net not kept:', e)
    if os.path.exists(ck): os.unlink(ck)
def memory():
    """The card test: every arm at full size to its peak, then the two largest as in the night: steps with the plant, a mark, held-out values, a checkpoint written and read."""
    get = data(9); ms = speed(get, 4)
    for k in ('r3', 'r2'):
        free = clean(); had = held(); ck = f'{a.keep}/state-memory.pt'; n, _ = train(k, 1, 12, get, f'memory {k}', lambda b: b.target + SHIFT * N.planted(b, 2), marks={12}, guard=False); values(n, each(VS[0][:50000])); op = N.adam(n); save(ck, n, op, 12, 24, [])
        n, _ = train(k, 1, 24, lambda: X, f'memory {k} again', ck=ck, guard=False) if (X := get()) else None; os.unlink(ck); p = 0 if a.cpu else torch.cuda.max_memory_allocated() / 2 ** 30; n = op = None; after = clean(); say(f'memory {k}: peak {p:.1f} GB, free {free:.1f} before, {after:.1f} after; {had:.2f} -> {held():.2f} held by us')
        if held() > had + .1 : die('memory is not given back')
    get.close(); say(f'MEMORY OK in {time.time() - T0:.0f} s')

torch.set_num_threads(2); VB = np.concatenate([v[::3] for v in VS])
if a.only == 'memory': memory(); sys.exit(0)
smoke(); get = data(9); ms = speed(get); get.close()
wall = lambda *g: sum(ms[k] * 1.06 + 4 for k in g)
f = f'{a.out}/steps.json'
ps = a.plant_steps or (max(4, a.steps // 4) if a.steps else PLANT); left = a.hours * 3600 - 600; pt = 2 * ps * wall('r1', 'r2', 'mix') / 1e3
if not a.steps and pt > .2 * left: say('the planted effect takes more than a fifth of the night')
if os.path.exists(f): steps = json.load(open(f))
elif a.steps: steps = a.steps
else:
    # the first seed whole in one night; the second, on as many positions, in another
    steps = min(int((left - pt) * 1e3 / (sum(wall(k) for s, k in PLAN if s == 1 and k != 'r3') + wall('r0') / 3)), 1_200_000_000 // BN)
    if steps * BN < FLOOR: die(f'only {steps * BN / 1e6:.0f}M positions an arm in {a.hours} h: too few to say anything')
json.dump(steps, open(f, 'w')); hrs = lambda g: steps * wall(g) / 3.6e6
say(f'PLAN: {steps} steps of {BN} = {steps * BN / 1e6:.0f}M positions an arm; hours: ' + ', '.join(f's{s} {k} {hrs(k):.2f}' for s, k in PLAN) + f'; plant {ps} steps, {pt / 3600:.2f} h')
if not os.path.exists(a.out + '/plant.json'):
    plant(ps, warm(1, steps))
    if a.only == 'plant': sys.exit(0)
if not os.path.exists(a.out + '/churn.json'): c = churn(None); say('a move changes:', c); json.dump(c, open(a.out + '/churn.json', 'w'))
if a.only == 'seed1': PLAN = PLAN[:6]
G = analyse.main(a.out, say)[0] if any(x.startswith('pred-') for x in os.listdir(a.out)) else {}
for seed, arm in PLAN:
    if os.path.exists(f'{a.out}/pred-{arm}-s{seed}.npz'): continue
    if ('r2', 'r1') in G and ('r2', 'mix') in G and not (a.tiny or a.mid) and min(G['r2', 'r1'][2], G['r2', 'mix'][2]) < 5 and not analyse.growing(analyse.curves(a.out), 'r2'):
        # r2 is out; small is trained all the same, and goes on to a second seed (with what it is compared to) if it can still reach its own bar
        s = G.get(('small', 'r1')); hope = s is None or s[2] >= 7 or analyse.growing(analyse.curves(a.out), 'small')
        if not (arm == 'small' and hope or s and hope and seed == 2 and arm in ('r1', 'mix', 'r2')): say(f'not trained, even the upper end of the gain of r2 is under 5%: seed {seed} {arm}'); continue
    if (time.time() - T0) / 3600 + hrs(arm) > a.hours + .5: say(f'left for another night: seed {seed} {arm}'); continue
    group(arm, seed, steps)
    if arm != 'r0': G, _ = analyse.main(a.out, say if arm not in ('r1', 'mix') else lambda *x: None)
v = analyse.main(a.out, lambda *x: None)[1]
if v and v.startswith('NO VERDICT') and a.hours - (time.time() - T0) / 3600 < 3: say('the planted effect is not repeated: under 3 hours left')
elif v and v.startswith('NO VERDICT') and not a.tiny: say('the planted effect once more, twice as long'); plant(2 * ps, warm(1, steps)); analyse.main(a.out, say)
say('run.py done')
