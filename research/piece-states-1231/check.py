"""check.py LIB ROWSBIN VALFILE JUDGED.npz [toy]: CPU checks before anything runs. Each prints a line; the last line is CHECKS OK or the program ends with an error."""
import subprocess, sys, tempfile, numpy as np, torch
import net as N, analyse
torch.set_num_threads(2); lib, rowsbin, val, judged = sys.argv[1:5]; f = N.Feed(lib); V = np.fromfile(val, np.uint8).reshape(-1, 32); J = np.load(judged)
def ok(c, m): print(('ok    ' if c else 'WRONG ') + m, flush=True); c or sys.exit(1)

# 1. rows, targets and buckets against the trainer of another branch
R = V[np.linspace(0, len(V) - 1, 20000).astype(int)]; a = f.feats(R)
with tempfile.NamedTemporaryFile() as t:
    t.write(R.tobytes()); t.flush(); L = subprocess.run([rowsbin, t.name], capture_output=True, text=True, check=True).stdout.splitlines()
bad = 0; ep = a['eptr']
for i, l in enumerate(L):
    w = l.split(';')
    for p in (0, 1): bad += sorted(a['rel'][p, ep[i]:ep[i + 1]].tolist()) != [int(x) for x in w[p].split(',') if x]
    bad += abs(float(w[2]) - a['target'][i]) > 2e-6 or int(w[3]) != a['bucket'][i]
ok(len(L) == 20000 and not bad, f'relation rows, targets and buckets of 20,000 positions as the trainer has them ({ep[-1] / 20000:.1f} relations a position)')
# 2. the two ends of each relation are the pieces its row names; the control keeps rows and counts and moves nearly all
P = a['psq'].shape[1]; own = lambda s, p: a['psq'][p][s] // 384; kind = lambda s, p: a['psq'][p][s] // 64 % 6
c = all((a['rel'][p] // 37520 == own(a['ea'], p)).all() and (a['rel'][p] % 10 == own(a['ev'], p) * 5 + kind(a['ev'], p)).all() for p in (0, 1)); ok(c, 'each relation joins the pieces its row names')
cnt = lambda x, y: np.bincount(x, minlength=P) + np.bincount(y, minlength=P); ok((cnt(a['ea'], a['ev']) == cnt(a['ma'], a['mv'])).all(), 'control: every piece gets as many messages as before')
pos = np.repeat(np.arange(len(R)), np.diff(a['pptr'])); ok((pos[a['ma']] == pos[a['ea']]).all() and (pos[a['mv']] == pos[a['ev']]).all(), f'control: they stay on their board; {100 * (a["ma"] != a["ea"]).mean():.0f}% go to another piece')
b2 = f.feats(R[::-1].copy()); ok(np.array_equal(np.sort(b2['ma'] - b2['pptr'][np.repeat(np.arange(len(R)), np.diff(b2['eptr']))]), np.sort(a['ma'] - a['pptr'][np.repeat(np.arange(len(R)), np.diff(a['eptr']))])), 'control: the shuffle depends on the position alone')
m = N.KMAP['cpu'].numpy()[a['rel']]; ok(len(np.unique(N.KMAP['cpu'])) < N.RELK and all((m[p] % 64 == a['psq'][p][a['ev']] % 64).all() and (m[p] // 64 % 10 == a['rel'][p] % 10).all() and (m[p] // 640 == a['psq'][p][a['ea']] // 64).all() for p in (0, 1)), "rows without the attacker's square name attacker's kind, victim and its square")
# 3. a fen becomes the record it describes
import chess
def board(r):
    b = chess.Board(None); o = int.from_bytes(r[:8].tobytes(), 'little'); i = 0
    for s in range(64):
        if o >> s & 1: c = r[8 + i // 2] >> 4 * (i & 1) & 15; b.set_piece_at(s, chess.Piece(int(c & 7) + 1, c < 8)); i += 1
    b.turn = r[27] == 0; return b
ok(all(np.array_equal(N.fen_rec(board(r).fen())[[*range(24), 27]], r[[*range(24), 27]]) for r in R[:2000]), 'fen -> record -> fen')
q = board(R[7]); at = {(x, y) for x, p in q.piece_map().items() for y in q.attacks(x) if q.piece_at(y) and q.piece_at(y).piece_type != 6}
sq = [s for s in range(64) if int.from_bytes(R[7][:8].tobytes(), 'little') >> s & 1]; w = slice(ep[7], ep[8]); ok({(sq[x - a['pptr'][7]], sq[y - a['pptr'][7]]) for x, y in zip(a['ea'][w], a['ev'][w])} == at, 'relations of a board against python-chess')
# 4. planted quantities against a plain count
b = N.Batch(f.feats(R[:300]), 'cpu')
def slow(r, order):
    q = board(r); s = 0; hit = lambda x: bool(q.attackers(not q.color_at(x), x)) and q.piece_type_at(x) != 6
    for x, p in q.piece_map().items():
        g = [y for y in q.attacks(x) if q.piece_at(y) and q.color_at(y) == p.color and q.piece_type_at(y) != 6]
        s += (1 if p.color == q.turn else -1) * (hit(x) and (order == 1 or (len(g) > 0 if order == 2 else any(hit(y) for y in g))))
    return s
ok(all(N.planted(b, o).tolist() == [slow(r, o) for r in R[:300]] for o in (1, 2, 3)), 'planted quantities 1, 2, 3 against python-chess')
# 5. gradients: sums of rows, both ways of adding, and the whole nets in double precision
torch.manual_seed(1); b = N.Batch(f.feats(R[:12]), 'cpu'); W = torch.randn(N.PIECE, 3, dtype=torch.double, requires_grad=True); L = N.List(b.psq, N.PIECE, 24, ptr=b.slots.ptr, to=b.pos)
for h in ('add', 'csr'): N.HOW[0] = h; ok(torch.autograd.gradcheck(lambda W: N.Sum.apply(W, L), (W,)), f'gradient of a sum of rows ({h})')
for arm in N.ARMS:
    n = N.Net(arm, H=8, D=6, K=8).double(); worst = 0.; o = {}
    with torch.no_grad():
        for p in n.parameters(): p.add_(torch.randn_like(p) * .02)
    for h in ('csr', 'add'): N.HOW[0] = h; n.zero_grad(); y = n(b); y.square().sum().backward(); o[h] = y.detach(); g = {k: p.grad.clone() for k, p in n.named_parameters()}
    assert torch.allclose(o['csr'], o['add'], atol=1e-12); m = 0
    for k, p in n.named_parameters():
        if k.startswith('pick'): continue               # not the true gradient, on purpose; next check
        for _ in range(6):
            i = g[k].abs().flatten().topk(min(40, p.numel())).indices[torch.randint(min(40, p.numel()), (1,))]; v = p.data.view(-1); x = v[i].item(); e = 1e-6; z = []
            for d in (e, -e): v[i] = x + d; z.append(n(b).square().sum().item())
            v[i] = x; num = (z[0] - z[1]) / (2 * e); worst = max(worst, abs(num - g[k].view(-1)[i].item()) / (1e-6 + abs(num) + abs(g[k].view(-1)[i].item()))); m += 1
    ok(worst < 1e-4, f'gradients of {arm}: {m} weights against differences, worst relative error {worst:.1e}')
# every arm begins as the pieces-only net it starts from, to the bit, and all its new parts learn within a few steps
N.HOW[0] = 'csr'; w = N.Net('r0', H=64, D=16, K=32); op = N.adam(w); bb = N.Batch(f.feats(R[:2000]), 'cpu')
for _ in range(30): N.step(w, op, [bb], [bb.target], 1e-3)
v0 = w(bb).detach(); st = w.state_dict(); same = []; dead = []
for arm in N.ARMS:
    n = N.Net(arm, H=64, D=16, K=32); n.load_state_dict(st, strict=False); same.append(torch.equal(n(bb).detach(), v0)); p0 = {k: p.detach().clone() for k, p in n.named_parameters()}; op = N.adam(n)
    for _ in range(5): N.step(n, op, [bb], [bb.target], 1e-3)
    dead += [f'{arm}.{k}' for k, p in n.named_parameters() if torch.equal(p, p0[k])]
ok(all(same), 'step 0: all seven arms give exactly the values of the net they start from'); ok(not dead, 'all their weights move within 5 steps ' + ' '.join(dead))
# nothing of a batch outlives its step, without Python's search for circles (this filled the card in the first night)
import gc, weakref
gc.collect(); gc.disable(); left = []
for arm in N.ARMS:
    n = N.Net(arm, H=64, D=16, K=32); op = N.adam(n); bb = N.Batch(f.feats(R[:500]), 'cpu'); t = bb.target + .05 * N.planted(bb, 2); N.step(n, op, [bb], [t], 1e-3)
    L = [x for x in [bb.rels, bb.pieces, bb.slots, *(bb._msg or []), *[y for z in bb._ends.values() for y in z if isinstance(y, N.List)]]]; L += [x._t for x in L if x._t is not None]; W = [weakref.ref(x) for x in [bb, bb.rel, *L, *[x.frm for x in L]]]; del bb, L, t; x = y = z = None
    left += [arm for w in W if w() is not None]
gc.enable(); ok(not left, 'a batch is freed at once after its step, in every arm ' + ' '.join(left))
# 6. the codes: forward is the row of the largest sum, backward that of the full mixture
Pn = len(b.psq); p = torch.softmax(torch.randn(Pn, 8, dtype=torch.double), 1).requires_grad_(); W = torch.randn(8 * N.PIECE, 5, dtype=torch.double, requires_grad=True); G = torch.randn(24, 5, dtype=torch.double)
o = N.Pick.apply(p, W, b.psq, b.slots); (o * G).sum().backward(); c = p.argmax(1); hard = torch.zeros(24, 5, dtype=torch.double).index_add_(0, b.pos, W[c * N.PIECE + b.psq]); p2 = p.detach().clone().requires_grad_(); W3 = W.detach().view(8, N.PIECE, 5)
soft = torch.zeros(24, 5, dtype=torch.double).index_add_(0, b.pos, torch.einsum('pk,kpd->pd', p2, W3[:, b.psq])); (soft * G).sum().backward(); ok(torch.allclose(o, hard) and torch.allclose(p.grad, p2.grad), 'codes: forward one row, backward the mixture')
# 7. the verdict's arithmetic: errors made to order, and every branch
rng = np.random.default_rng(0); t = J['t0']; lo = lambda q: np.log(q / (1 - q)); u = np.clip(t, .02, .98); z = lambda s: lo(np.clip(u + rng.normal(0, s, len(u)), .02, .98)); E = {(k, 1): ((1 / (1 + np.exp(-z(s))) - t) ** 2,) for k, s in (('x', .09), ('y', .1))}; g = analyse.gain(E, 'x', 'y', [1])
ok(abs(g[0] - 19) < 4 and g[1] < g[0] < g[2], f'gain of a net with 19% less error by construction: {g[0]:.1f} [{g[1]:.1f}, {g[2]:.1f}]')
r, l, h, w, z = (20, 15, 25), (4, 2, 6), (8, 6, 10), (1, .5, 1.5), (.1, -.1, .3)
def v(g10=r, c=(r, r), small=(r, r), code=r, look=True, vc=(w, w), vs=w, vk=w, up=(), n=(2, 2, 2)): return analyse.verdict(g10, c, small, code, look, vc, vs, vk, up, n)
T = [(v(g10=(5, 1, 9)), 'BROKEN'), (v(look=False), 'GO'), (v(c=(r, l), look=False), 'NO VERDICT'), (v(c=(r, h), look=None), 'NO VERDICT'), (v(c=(r, l), small=(l, l)), 'CLOSED'), (v(c=(r, l), up=['r2']), 'STILL GROWING'), (v(c=(r, l), look=False, up=['r2']), 'STILL GROWING'), (v(up=['r2']), 'GO'), (v(n=(1, 1, 1)), 'SECOND NIGHT'), (v(c=(r, (4, 1, 7)), n=(1, 1, 1)), 'SECOND NIGHT'), (v(c=(r, (4, 1, 7)), look=False, n=(1, 1, 1)), 'SECOND NIGHT'), (v(c=(r, (2, 0, 4)), n=(1, 1, 1)), 'CLOSED'), (v(c=(r, (2, 0, 4)), look=False, n=(1, 1, 1)), 'NO VERDICT'), (v(c=(r, (2, 0, 4)), up=['r2'], n=(1, 1, 1)), 'STILL GROWING'), (v(c=(r, h), n=(1, 0, 0), small=None, code=None), 'SECOND NIGHT'), (v(n=(2, 1, 2)), 'GO: code8;'), (v(n=(2, 1, 1)), 'CEILING PASSED, buildable'), (v(g10=(5, 1, 9), n=(1, 1, 1)), 'BROKEN'), (v(c=(r, h)), 'BETWEEN'), (v(vc=(w, z)), 'YARDSTICKS DISAGREE'), (v(small=(l, r), code=l), 'CEILING PASSED, NEITHER'), (v(small=None, code=None), 'CEILING PASSED, buildable'),
     (v(small=None, code=l), 'CEILING PASSED, buildable'), (v(code=l), 'GO: small;'), (v(small=(r, l)), 'GO: code8;'), (v(small=(h, h), code=None), 'GO: small;'), (v(vs=z, code=l), 'CEILING PASSED, NEITHER'), (v(), 'GO: small, code8;')]
ok(all(x.startswith(y) for x, y in T), f'the {len(T)} verdicts: ' + '; '.join(x[:30] for x, y in T if not x.startswith(y)))
k = J['k1']; print('      kinds:', ', '.join(f'{n} {100 * x:.1f}%' for n, x in zip(J['kinds'], k.mean(0))))
H = lambda *g: {'r1': [100] * 4, 'mix': [100] * 4, 'r2': [100 - x for x in g]}
ok([analyse.growing([H(*g)], 'r2') for g in ((0, 1, 2, 3), (0, 1, 1.5, 2), (0, 3, 2, 4.5), (-6, -4, -2, -.5), (5, 5, 5, 5))] == [True, False, False, False, False], 'which gains still grow')
print('CHECKS OK')
