"""nets.py CHEAP MAIN OUT JOB...: small nets on the learning set, foretelling the main set's children. JOB = kind:arm:size:seed:weight
kind  t (tiny: piece squares, 2 x 128; w: 2 x 512) | f (64 over the frozen 1,024) | b (64 over board and present facts)
arm   score events shuffled present | ev evshuf (events only) | plscore plbits (planted world) | ppscore ppbits ppshuf (second planted world: pairs)
size  1, 4, 16: one n-th of the games. Writes OUT/JOB.npz: val losses, score (logit) and event probabilities for the main children."""
import sys, os, time
import numpy as np, torch
from torch import nn
import torch.nn.functional as F
from lib import *
torch.set_num_threads(int(os.environ.get('TH', 1)))
HANG = np.array([0, 3, 8, 8, 11, 15, 0, 3, 8, 8, 11, 15, 0], 'f4') / 100
def planted(r):  # what "attacked and not guarded" adds to the side to move's expected score
    h = (r['now'] >> 5 & 1).astype('f4') * HANG[r['board']]; return np.where(r['board'] > 6, h, -h).sum(1)
def pairs_of(b, seed=7, n=60):
    """n pairs of (piece code, square), each together on 1 to 5% of the boards, worth +12 or -12 hundredths: the second planted world"""
    rng = np.random.default_rng(seed); s = b[np.sort(rng.choice(len(b), 40000, False))]; out = []
    while len(out) < n:
        q = s[rng.integers(len(s))]; i, j = rng.choice(np.flatnonzero(q), 2, False); f = ((s[:, i] == q[i]) & (s[:, j] == q[j])).mean(); t = (int(i), int(q[i]), int(j), int(q[j]), .12 if rng.random() < .5 else -.12)
        if .01 <= f <= .05 and all(t[:4] != o[:4] for o in out): out.append(t)
    return out
def paired(b, pairs):
    add = np.zeros(len(b), 'f4'); bit = np.zeros((len(b), 64), 'u2')
    for i, p, j, q, v in pairs: on = (b[:, i] == p) & (b[:, j] == q); add += v * on; bit[on, i] = 1; bit[on, j] = 1
    return add, bit
def piece_rows(b):
    n = len(b); out = np.full((n, 2, 32), 768, 'i4'); i, s = np.nonzero(b); c = b[i, s].astype('i4') - 1
    first = np.searchsorted(i, np.arange(n)); k = np.arange(len(i)) - first[i]
    out[i, 0, k] = c * 64 + s; out[i, 1, k] = (c + 6) % 12 * 64 + (s ^ 56); return out
def shuffled(r, K, seed=5, what=None):
    """each piece gets the events of a piece of its kind and side in another position of like phase and score"""
    b = np.asarray(r['board']); ev = np.array(r['ev'] if what is None else what); i, s = np.nonzero(b); g = cells(r, K)[i] * 13 + b[i, s]
    rng = np.random.default_rng(seed); a = np.lexsort((rng.random(len(g)), g)); z = np.lexsort((rng.random(len(g)), g))
    v = ev[i, s]; w = v.copy(); w[a] = v[z]; ev[i, s] = w; return ev
class Net(nn.Module):
    def __init__(s, kind, wide=64):
        super().__init__(); s.kind = kind
        if kind in 'tw': w = 128 if kind == 't' else 512; s.emb = nn.EmbeddingBag(769, w, mode='sum', padding_idx=768); s.b = nn.Parameter(torch.full((w,), .3)); nn.init.normal_(s.emb.weight, 0, .06); h = 2 * w
        else: s.l = nn.Linear(1024 if kind == 'f' else 768 + 640, wide); h = wide
        s.a = nn.Linear(h, 16); s.o = nn.Linear(16, 1); s.skip = nn.Linear(h, 1); s.e = nn.Linear(h, 640)
        if kind in 'tw':
            with torch.no_grad(): s.emb.weight[768] = 0
    def forward(s, x, want):
        if s.kind in 'tw': n = len(x); h = (s.emb(x.view(2 * n, 32)) + s.b).clamp(0, 1).view(n, -1)
        else: h = F.relu(s.l(x))
        return (s.o(F.relu(s.a(h))) + s.skip(h))[:, 0], s.e(h).view(-1, 64, 10) if want else None
if __name__ == '__main__':
    r, X = load(sys.argv[1]); m, XM = load(sys.argv[2]); out = sys.argv[3]; os.makedirs(out, exist_ok=True)
    ok = np.load(sys.argv[1] + '.keep.npz'); keep, K = ok['keep'], float(ok['K']); g = r['game']; val = g % 20 == 0
    y0 = logistic(r['s'][:, 0] / K).astype('f4'); B = np.asarray(r['board']); BM = np.asarray(m['board'])
    P = {'t': (piece_rows(B), piece_rows(BM))}
    def rows(kind, i, test=False):
        if kind in 'tw': return torch.from_numpy(P['t'][test][i]).long()
        if kind == 'f': return torch.from_numpy(np.asarray((XM if test else X)[i], 'f4') / 64)
        q = (m if test else r)[i]; n = len(q); a = np.zeros((n, 832), 'f4'); a[np.arange(n)[:, None], np.where(q['board'] == 0, 768 + np.arange(64), (q['board'].astype('i4') - 1) * 64 + np.arange(64))] = 1
        return torch.from_numpy(np.hstack([a[:, :768], bits(q['now'], 10).reshape(n, 640).astype('f4')]))
    cache = {}
    add, pbit = paired(B, pairs_of(B)) if any(':pp' in j for j in sys.argv[4:]) else (None, None)
    for job in sys.argv[4:]:
        kind, arm, size, seed, lam = job.split(':'); size, seed, lam = int(size), int(seed), float(lam); f = f'{out}/{job}.npz'
        if os.path.exists(f): continue
        t0 = time.time(); torch.manual_seed(seed); rng = np.random.default_rng(seed)
        tr = np.flatnonzero(keep & ~val & (g % 20 != 0) & (g // 20 % size == seed % size)); va = np.flatnonzero(keep & val)
        y = np.clip(y0 + planted(r), 0, 1).astype('f4') if arm.startswith('pl') else np.clip(y0 + add, 0, 1).astype('f4') if arm.startswith('pp') else y0
        aux = arm in ('events', 'shuffled', 'present', 'plbits', 'ppbits', 'ppshuf', 'ev', 'evshuf'); only = arm in ('ev', 'evshuf')
        if arm in ('shuffled', 'evshuf') and 'sh' not in cache: cache['sh'] = shuffled(r, K)
        if arm == 'ppshuf': cache['ps'] = shuffled(r, K, what=pbit)
        T = {'ppbits': pbit, 'ppshuf': cache.get('ps'), 'events': r['ev'], 'ev': r['ev'], 'shuffled': cache.get('sh'), 'evshuf': cache.get('sh'), 'present': r['now'], 'plbits': r['now']}.get(arm)
        use = torch.tensor([float(j == 5 if arm == 'plbits' else j == 0 if arm.startswith('pp') else True) for j in range(10)])
        def aux_loss(z, i):
            t = torch.from_numpy(bits(np.asarray(T[i]), 10).astype('f4')); mask = torch.from_numpy((B[i] > 0).astype('f4'))[..., None] * use
            return (F.binary_cross_entropy_with_logits(z, t, reduction='none') * mask).sum() / mask.sum()
        net = Net(kind); opt = torch.optim.Adam(net.parameters(), 1e-3 if kind in 'tw' else 5e-4); bs = 1024
        epochs = {1: 8, 4: 14, 16: 24}[size]; steps = epochs * (len(tr) // bs); sch = torch.optim.lr_scheduler.OneCycleLR(opt, 3e-3 if kind in 'tw' else 1.5e-3, steps, pct_start=.1)
        best = (9e9,); log = []
        for ep in range(epochs):
            p = rng.permutation(tr); net.train()
            for k in range(len(tr) // bs):
                i = np.sort(p[k * bs:(k + 1) * bs]); s, z = net(rows(kind, i), aux); loss = 0
                if not only: loss = ((torch.sigmoid(s) - torch.from_numpy(y[i])) ** 2).mean() / .02
                if aux: loss = loss + lam * aux_loss(z, i) / .15
                opt.zero_grad(); loss.backward(); opt.step(); sch.step()
            net.eval(); ls = la = 0
            with torch.no_grad():
                for k in range(0, len(va), 4096):
                    i = va[k:k + 4096]; s, z = net(rows(kind, i), aux); ls += float(((torch.sigmoid(s) - torch.from_numpy(y[i])) ** 2).sum()); la += float(aux_loss(z, i)) * len(i) if aux else 0
            ls /= len(va); la /= len(va); log.append((ls, la)); crit = la if only else ls
            if crit < best[0]: best = (crit, ls, la, ep, {k: v.clone() for k, v in net.state_dict().items()})
        net.load_state_dict(best[4]); S = []; Z = []
        with torch.no_grad():
            for k in range(0, len(m), 4096):
                s, z = net(rows(kind, np.arange(k, min(k + 4096, len(m))), True), aux); S.append(s.numpy()); Z.append(torch.sigmoid(z).numpy().astype('f4') if aux and only else None)
        np.savez(f, s=np.concatenate(S), log=np.array(log), best=np.array(best[1:4]), n=len(tr), **({'z': (np.concatenate(Z) * (BM > 0)[..., None]).astype('f2')} if only else {}))
        print(f'{job} n {len(tr)} score {best[1]:.6f} second {best[2]:.5f} at epoch {best[3]} of {epochs}, {time.time() - t0:.0f} s', flush=True)
