"""seeds.py PROCS: confirmed mistakes of bet-mistakes-1231 at 5 hundredths or more, with every own turn and all boards of their games -> seeds.json: [{id, w, part, m, b, loss, fen, ply, fens: [all boards by ply], own: [plies of own turns after the book]}]"""
import json, glob, gzip, io, sys, chess, chess.pgn
import multiprocessing
from eng import ej
P = {int(l.split('\t')[0]): l.rstrip('\n').split('\t') for l in open('mist/pos.tsv')}; W = {}
for f in glob.glob('mist/s2.?'):
    for r in map(json.loads, open(f)):
        z = {x: ej([q[0][0], q[1][0]]) for x, q in r['j'].items()}; L = z[r['b']] - z[r['m']]; p = P[r['id']]
        if r['big'] and L >= .05: W.setdefault(p[4], {})[p[9]] = dict(id=r['id'], w=float(p[3]), part=int(p[1]), op=p[2], m=r['m'], b=r['b'], loss=round(L, 4), fen=p[9], ply=int(p[5]))
def one(a):
    f, k, txt = a; g = chess.pgn.read_game(io.StringIO(txt)); us = g.headers['White'] == 'rustduck'; b = g.board(); F = [b.fen()]; own = []
    for n in g.mainline():
        if b.turn == us and 'book' not in ' '.join(n.comments) and b.legal_moves.count() > 1: own.append(len(F) - 1)
        b.push(n.move); F.append(b.fen())
    return [dict(W[f][x], fens=F, own=own, k=i, game=f'{f}-{k}') for i, x in enumerate(F) if i in own and x in W[f]]
def games():
    k = 0
    for f in W:
        buf = []
        for l in gzip.open(f'pgn/{f}.pgn.gz', 'rt'):
            if l.startswith('[Event ') and buf: k += 1; yield f, k, ''.join(buf); buf = []
            buf.append(l)
        k += 1; yield f, k, ''.join(buf)
with multiprocessing.get_context("fork").Pool(int(sys.argv[1])) as Q: R = [x for r in Q.imap(one, games(), 20) for x in r]
S = {r['id']: r for r in R}; json.dump(sorted(S.values(), key=lambda r: r['id']), open('seeds.json', 'w')); print(sum(map(len, W.values())), 'wanted', len(S), 'found', len({r['game'] for r in S.values()}), 'games')
