"""Fixed-node decision quality by node count. job.py <seed> <seconds> <out> <rustduck> <clover> <stockfish>
Each position: every variant picks a move at each node count; Stockfish then scores every
distinct move (1M nodes, searchmoves). One JSON line per position."""
import json, random, sys, time
from uci import E
seed, tmax, out, rd, cl, sf = int(sys.argv[1]), float(sys.argv[2]), *sys.argv[3:7]
T0 = time.time(); random.seed(9000 + seed)
L = [l.strip() for l in open('diagjob/openings.epd')]
BASE = {'PartialIter': 0, 'LmrRound1024': 512, 'LmrAllNodeSlope1024': 0, 'LmrAllNodeMinDepth': 6, 'LmrDeepSlope1024': 0,
        'SeDoubleMargin': 0, 'RfpMaxDepth': 7, 'CaptureHistorySeeCentre': 0, 'LmrHistMul1024': 1080, 'CorrWeightPawn': 59,
        'CorrWeightNonPawn': 50, 'CorrWeightMinor': 47, 'CorrWeightCont': 42, 'SePathPliesX4': 8, 'AspirationWindow': 30}
V = {'base': {}, 'partial': {'PartialIter': 1}, 'ctl': {'LmrRound1024': 520}, 'allnode': {'LmrAllNodeSlope1024': 100, 'LmrAllNodeMinDepth': 8},
     'deeplmr': {'LmrDeepSlope1024': 64}, 'dext': {'SeDoubleMargin': 20}, 'rfp10': {'RfpMaxDepth': 10},
     'capcentre': {'CaptureHistorySeeCentre': 4000}, 'hist50': {'LmrHistMul1024': 540},
     'corr50': {'CorrWeightPawn': 30, 'CorrWeightNonPawn': 25, 'CorrWeightMinor': 24, 'CorrWeightCont': 21}}
R = E([rd], {'Hash': 64}); C = E([cl], {'Hash': 64}); S = E([sf], {'Hash': 64, 'UCI_ShowWDL': 'true'})
def position():
    while True:
        f = random.choice(L); mv = []; t = random.randint(6, 80); S.new(); s = 0
        while len(mv) < t:
            bm, it = S.go(f, mv, f'nodes {random.choice([1500, 3000, 6000])}')
            if bm == '(none)' or not it: break
            s = it[-1]['s']
            if abs(s) > 350: break
            mv.append(bm)
        if len(mv) == t and abs(s) < 300: return f, mv
cur = dict(BASE)
def setv(o):
    for k, v in {**BASE, **o}.items():
        if cur[k] != v: R.w(f'setoption name {k} value {v}'); cur[k] = v
k = 0
with open(out, 'w') as fo:
    while time.time() - T0 < tmax:
        f, mv = position(); r = {}
        def ask(e, n, name, warm=()):
            e.new()
            # warm: first search the earlier positions of the game, as in play, so
            # hash and history tables carry over.
            for w in warm: e.go(f, mv[:w], f'nodes {n}')
            bm, it = e.go(f, mv, f'nodes {n}'); it = [x for x in it if x['pv']]
            r[f'{name}@{n // 1000}'] = [bm, it[-1]['s'], it[-1]['d']]
        lv = [100000, 500000] + ([2000000] if k % 4 == 0 else [])
        for n in lv: ask(C, n, 'clover')
        names = list(V); random.shuffle(names)
        for v in names:
            setv(V[v])
            for n in lv if v == 'base' else lv[:2]: ask(R, n, v)
        if k % 2 == 0 and len(mv) >= 6:
            setv({})
            for n in lv[:2]:
                ask(C, n, 'cloverwarm', (-6, -4, -2)); ask(R, n, 'basewarm', (-6, -4, -2))
        ms = sorted({x[0] for x in r.values()}); J = {}
        if len(ms) > 1:
            for m in ms:
                S.new(); _, it = S.go(f, mv, f'nodes 1000000 searchmoves {m}'); x = [y for y in it if not y['b']][-1]
                J[m] = [x['s'], x['wdl']]
        fo.write(json.dumps(dict(k=k, ply=len(mv), r=r, j=J)) + '\n'); fo.flush(); k += 1
