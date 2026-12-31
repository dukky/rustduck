"""net.py: the arms of the piece-state test (README.md) and the arrays they read.

An arm is a sum of rows into an accumulator for each perspective, then the engine's kind of small head:
  r0     pieces only
  r1     + one row for each relation: today's net. Every relation enters alone
  r2     + a state for each piece: a vector summed from its own relations, through a small net of its own, then summed over the pieces. Two relations of one piece meet
  mix    r2 with the relations dealt out at random among the pieces: same tables, same sizes, same depth, same number of messages at each piece, wrong pieces
  r3     r2, and the states are sent once more along the relations (four matrices: attacker/victim, friend/enemy), then a second small net
  code8  r1, and each piece picks one of 8 rows for its kind and square by the largest of 8 sums over its own relations: what an engine could update move by move
"""
import ctypes, math, os, zlib
import numpy as np, torch
from torch.autograd import Function

PIECE, KINGS, REL, CODES, SCALE = 768, 32, 75040, 8, 400.0
ARMS = ('r0', 'r1', 'r2', 'mix', 'r3', 'code8')

# ---- arrays

class COut(ctypes.Structure):
    _fields_ = [(n, ctypes.c_void_p) for n in 'pptr eptr psq kb rel ea ev ma mv bucket target'.split()] + [('cap', ctypes.c_int64)]

class Feed:
    def __init__(self, lib, paths=(), buffer=0, seed=1, stride=1, skip=0.0, leave_out=None):
        L = self.L = ctypes.CDLL(lib); P, I = ctypes.c_void_p, ctypes.c_int64
        L.feed_open.restype = P; L.feed_open.argtypes = [ctypes.c_char_p, I, ctypes.c_uint64, ctypes.c_uint64, ctypes.c_float, P, I]
        L.feed_next.restype = I; L.feed_next.argtypes = [P, I, P, P]
        L.feed_feats.restype = I; L.feed_feats.argtypes = [P, P, I, P]
        L.feed_counts.argtypes = [P, P]; L.feed_free.argtypes = [P]; L.feed_raw.restype = I; L.feed_raw.argtypes = [ctypes.c_char_p, I, I, P]
        k = np.zeros((0, 32), np.uint8) if leave_out is None else np.ascontiguousarray(leave_out)
        self.f = L.feed_open('\n'.join(paths).encode(), buffer, seed, stride, skip, k.ctypes.data, len(k))
    def free(self): self.L.feed_free(self.f); self.f = None
    def _call(self, n, go):
        pc, cap = 32 * n, 64 * n; a = dict(pptr=np.empty(n + 1, np.int32), eptr=np.empty(n + 1, np.int32), psq=np.empty(2 * pc, np.int32), kb=np.empty((2, n), np.int32), rel=np.empty((2, cap), np.int32),
                                           bucket=np.empty(n, np.int32), target=np.empty(n, np.float32), **{k: np.empty(cap, np.int32) for k in ('ea', 'ev', 'ma', 'mv')})
        o = COut(*[a[k].ctypes.data for k, _ in COut._fields_[:-1]], cap); r = go(ctypes.byref(o))
        assert r >= 0, 'more than 64 relations a position on average'
        p, e = r & 0xffffffff, r >> 32
        a['psq'] = a['psq'][:2 * p].reshape(2, p); a['rel'] = a['rel'][:, :e]
        for k in ('ea', 'ev', 'ma', 'mv'): a[k] = a[k][:e]
        return a
    def next(self, n, raw=False):
        b = np.empty((n, 32), np.uint8) if raw else None
        a = self._call(n, lambda o: self.L.feed_next(self.f, n, o, b.ctypes.data if raw else None)); return (a, b) if raw else a
    def feats(self, recs):
        recs = np.ascontiguousarray(recs); return self._call(len(recs), lambda o: self.L.feed_feats(self.f, recs.ctypes.data, len(recs), o))
    def counts(self): c = np.zeros(2, np.uint64); self.L.feed_counts(self.f, c.ctypes.data); return int(c[0]), int(c[1])
    def raw(self, path, chunk, n): b = np.empty((n, 32), np.uint8); m = self.L.feed_raw(path.encode(), chunk, n, b.ctypes.data); return b[:m]

def fen_rec(fen):
    """A FEN as a stored record (score and result 0)."""
    w = fen.split(); r = np.zeros(32, np.uint8); P = []
    for y, row in enumerate(w[0].split('/')):
        x = 0
        for c in row:
            if c.isdigit(): x += int(c)
            else: P.append(((7 - y) * 8 + x, 'pnbrqk'.index(c.lower()) | (8 if c.islower() else 0))); x += 1
    P.sort(); occ = sum(1 << s for s, _ in P); r[:8] = np.frombuffer(occ.to_bytes(8, 'little'), np.uint8)
    for i, (_, c) in enumerate(P): r[8 + i // 2] |= c << (4 * (i & 1))
    r[26] = 1; r[27] = w[1] == 'b'; return r

# ---- sums of table rows: a list (row of the result, row of the table), each entry counting once. Backward is the same with the roles swapped.
# 'csr' multiplies by a sparse matrix (no colliding writes); 'add' is index_add_. The run takes the faster one on its card.

HOW = ['csr']
class List:
    """n results, m table rows; `to` ascending (ptr given) or not."""
    def __init__(s, frm, m, n, ptr=None, to=None):
        s.frm, s.m, s.n = frm, m, n; s.ptr, s.to_ = ptr, to; s._t = None
        if ptr is None: s._sort()
    def _sort(s):
        o = torch.argsort(s.to_); s.frm = s.frm[o]; s.to_ = s.to_[o]; c = torch.bincount(s.to_, minlength=s.n); s.ptr = torch.cat([c.new_zeros(1), c.cumsum(0)])
    @property
    def to(s):
        if s.to_ is None: s.to_ = torch.repeat_interleave(torch.arange(s.n, device=s.frm.device), s.ptr[1:] - s.ptr[:-1])
        return s.to_
    @property
    def t(s):
        if s._t is None: s._t = List(s.to, s.n, s.m, to=s.frm.long()); s._t._t = s
        return s._t
    def mul(s, W):
        if HOW[0] == 'add': return W.new_zeros(s.n, W.shape[1]).index_add_(0, s.to, W.index_select(0, s.frm))
        return torch.sparse_csr_tensor(s.ptr.int(), s.frm.int(), W.new_ones(len(s.frm)), (s.n, s.m), check_invariants=False) @ W

class Sum(Function):
    @staticmethod
    def forward(ctx, W, L): ctx.L = L; return L.mul(W)
    @staticmethod
    def backward(ctx, G): return ctx.L.t.mul(G), None

class Pick(Function):
    """Sum over the pieces of row [code of the piece, its kind and square], where p (pieces x codes) are the probabilities behind the codes. Forward takes the row of the largest;
    backward gives p the gradient the full mixture sum_k p_k row_k would have at this output (straight-through)."""
    @staticmethod
    def forward(ctx, p, W, psq, slots):
        c = p.argmax(1); ctx.L = List(c * PIECE + psq, len(W), slots.n, ptr=slots.ptr, to=slots.to); ctx.psq = psq; ctx.save_for_backward(W); return ctx.L.mul(W)
    @staticmethod
    def backward(ctx, G):
        W, = ctx.saved_tensors; k = len(W) // PIECE; D = (G @ W.t()).view(len(G), k, PIECE)
        return D[ctx.L.to, :, ctx.psq], ctx.L.t.mul(G), None, None

class Batch:
    def __init__(s, a, dev):
        g = lambda k: torch.from_numpy(a[k]).to(dev, non_blocking=True)
        n = s.n = a['kb'].shape[1]; pp, ep = g('pptr').long(), g('eptr').long(); P = s.P = int(a['psq'].shape[1]); E = s.E = int(a['rel'].shape[1])
        two = lambda ptr, m: torch.cat([ptr, ptr[1:] + m])
        s.psq = g('psq').long().reshape(-1); s.rel = g('rel').long().reshape(-1); kb = g('kb').long().reshape(-1)
        s.slots = List(torch.arange(2 * P, device=dev), 2 * P, 2 * n, ptr=two(pp, P)); s.pos = s.slots.to
        s.kpsq = kb[s.pos] * PIECE + s.psq
        s.pieces = List(s.kpsq, KINGS * PIECE, 2 * n, ptr=s.slots.ptr, to=s.pos); s.rels = List(s.rel, REL, 2 * n, ptr=two(ep, E))
        s.bucket = g('bucket').long(); s.target = g('target'); s.e = {k: g(k).long() for k in ('ea', 'ev', 'ma', 'mv')}
        s._ends = {}; s._msg = None
        s.own = (s.psq < PIECE // 2).view(2, P)
    def ends(s, a, v):
        """Relations by the piece they start from and by the piece they reach."""
        if a not in s._ends: s._ends[a] = [List(s.rel, REL, 2 * s.P, to=torch.cat([s.e[k], s.e[k] + s.P])) for k in (a, v)]
        return s._ends[a]
    def one(s, idx, m): return List(idx, m, len(idx), ptr=torch.arange(len(idx) + 1, device=idx.device), to=torch.arange(len(idx), device=idx.device))
    def messages(s):
        """Lists piece -> piece: (friends I attack, enemies I attack, friends that attack me, enemies that attack me)."""
        if s._msg is None:
            a, v = [torch.cat([s.e[k], s.e[k] + s.P]) for k in ('ea', 'ev')]; o = s.own.view(-1); fr = o[a] == o[v]; m = 2 * s.P
            out = [List(v[w], m, m, to=a[w]) for w in (fr, ~fr)]; s._msg = out + [l.t for l in out]
        return s._msg

def planted(b, order):
    """Known quantities of a position, own minus other's (side to move's view): 1 = pieces an enemy attacks (each relation alone tells it);
    2 = attacked pieces that also guard a piece (two relations of one piece); 3 = attacked pieces that guard an attacked piece (its neighbour's relation too)."""
    a, v = b.e['ea'], b.e['ev']; o = b.own[0]; P = b.P; z = lambda: torch.zeros(P, device=o.device); one = torch.ones(b.E, device=o.device); en = o[a] != o[v]
    hit = (z().index_add_(0, v, one * en) > 0).float()
    if order == 1: f = hit
    else: f = hit * (z().index_add_(0, a, one * ~en * (hit[v] if order == 3 else 1)) > 0)
    return torch.zeros(b.n, device=o.device).index_add_(0, b.pos[:P], f * torch.where(o, 1., -1.))

# ---- the nets

class Net(torch.nn.Module):
    def __init__(s, arm, H=512, D=128, K=256, seed=1, dev='cpu'):
        super().__init__(); s.arm, s.H = arm, H; s.dev = dev; s.seed = seed; p = s.par
        assert arm in ARMS
        p('ft_k', (KINGS * PIECE, H), 0.0); p('ft', (PIECE, H), 0.05); p('ft_b', (H,), 0.0, 0.3)
        if arm != 'r0': p('rel', (REL, H), 0.02)
        if arm in ('r2', 'mix', 'r3'):
            p('st_k', (KINGS * PIECE, D), 0.0); p('st', (PIECE, D), 0.2); p('st_a', (REL, D), 0.2); p('st_v', (REL, D), 0.2); p('st_b', (D,), 0.0)
            p('up1', (K, D), D ** -.5); p('up1_b', (K,), 0.0); p('to1', (H, K), 0.1 * K ** -.5)
        if arm == 'r3':
            for i in range(4): p(f'msg{i}', (D, D), 0.5 * D ** -.5)
            p('up2', (K, D), D ** -.5); p('up2_b', (K,), 0.0); p('to2', (H, K), 0.1 * K ** -.5)
        if arm == 'code8': p('pick', (PIECE, CODES), 0.5); p('pick_a', (REL, CODES), 0.5); p('pick_v', (REL, CODES), 0.5); p('row', (CODES * PIECE, H), 0.02)
        p('l1', (8 * 16, H), 0.3 * H ** -.5 * 4); p('l1_b', (8 * 16,), 0.0, 0.3); p('l2', (8, 32, 15), 0.25); p('l2_b', (8, 32), 0.0, 0.25); p('l3', (8, 32), 0.2); p('l3_b', (8,), 0.0)
    def par(s, name, shape, sd, mean=0.0):
        # the same start for what arms share, whatever else they have
        g = torch.Generator().manual_seed(zlib.crc32(f'{name}/{s.seed}'.encode())); x = torch.empty(shape); x.normal_(mean, sd, generator=g) if sd else x.fill_(mean)
        s.register_parameter(name, torch.nn.Parameter(x.to(s.dev)))
    def codes(s, b):
        a, v = b.ends('ea', 'ev'); return Sum.apply(s.pick, b.one(b.psq, PIECE)) + Sum.apply(s.pick_a, a) + Sum.apply(s.pick_v, v)
    def forward(s, b):
        H, F = s.H, torch.nn.functional
        acc = Sum.apply((s.ft_k.view(KINGS, PIECE, H) + s.ft).view(-1, H), b.pieces) + s.ft_b
        if s.arm != 'r0': acc = acc + Sum.apply(s.rel, b.rels)
        if s.arm in ('r2', 'mix', 'r3'):
            D = s.st.shape[1]; A, V = b.ends('ma', 'mv') if s.arm == 'mix' else b.ends('ea', 'ev')
            x = Sum.apply((s.st_k.view(KINGS, PIECE, D) + s.st).view(-1, D), b.one(b.kpsq, KINGS * PIECE)) + Sum.apply(s.st_a, A) + Sum.apply(s.st_v, V) + s.st_b
            h = F.relu(x); acc = acc + F.linear(Sum.apply(F.relu(F.linear(h, s.up1, s.up1_b)), b.slots), s.to1)
            if s.arm == 'r3':
                for i, L in enumerate(b.messages()): x = x + F.linear(Sum.apply(h, L), s.__getattr__(f'msg{i}'))
                acc = acc + F.linear(Sum.apply(F.relu(F.linear(F.relu(x), s.up2, s.up2_b)), b.slots), s.to2)
        if s.arm == 'code8': acc = acc + Pick.apply(torch.softmax(s.codes(b), 1), s.row, b.psq, b.slots)
        a = acc.clamp(0, 1); a = a[:, :H // 2] * a[:, H // 2:]; x = torch.cat([a[:b.n], a[b.n:]], 1)
        i = b.bucket; z = F.linear(x, s.l1, s.l1_b).view(b.n, 8, 16)[torch.arange(b.n, device=x.device), i]; u = z[:, :15].clamp(0, 1) ** 2
        u = (torch.einsum('nhi,ni->nh', s.l2[i], u) + s.l2_b[i]).clamp(0, 1) ** 2
        return (u * s.l3[i]).sum(1) + s.l3_b[i] + z[:, 15]

def adam(net): return torch.optim.Adam(net.parameters(), lr=1e-3, betas=(.9, .999), eps=1e-8, **({'fused': True} if next(net.parameters()).is_cuda else {'foreach': True}))
def rate(i, n, top=1e-3, end=1e-5, warm=0.01):
    w = max(1, int(n * warm)); return top * (i + 1) / w if i < w else end + (top - end) * .5 * (1 + math.cos(math.pi * (i - w) / max(1, n - w)))
def step(net, opt, B, T, lr):
    """One step on a batch given in parts (B, T: lists), which only saves memory."""
    for g in opt.param_groups: g['lr'] = lr
    s = 0.
    for b, t in zip(B, T): l = ((torch.sigmoid(net(b)) - t) ** 2).mean() / len(B); l.backward(); s = s + l.detach()
    opt.step(); opt.zero_grad(set_to_none=True)
    with torch.no_grad(): torch._foreach_clamp_min_(list(net.parameters()), -1.98); torch._foreach_clamp_max_(list(net.parameters()), 1.98)
    return s
