"""prep.py M0.tsv.gz M2.tsv.gz OUT.npz: the judged positions of net-gain-1229 as records, their truth (expected score, side to move, from two outside engines), and the kind of each position.
M0: 10,000 quiet game positions, the usual measure. M1: the squared error at 31,446 nodes of real searches (26,065 positions), where pieces do hang. Kinds are ours, from the rules of chess:
  pinned guard    a piece pinned to its king guards a piece of its side that the enemy attacks
  overloaded      a piece is the only guard of two or more attacked pieces of its side
  hanging guard   a piece that can be taken at a profit (unguarded, or attacked by something cheaper) guards an attacked piece of its side
  pin             any piece pinned to its king;   hangs: any piece can be taken at a profit;   calm: none of all these"""
import gzip, sys, chess, numpy as np
from net import fen_rec
VAL = {1: 1, 2: 3, 3: 3, 4: 5, 5: 9, 6: 99}; KINDS = ['pinned guard', 'overloaded', 'hanging guard', 'pin', 'hangs', 'calm']
def kinds(fen):
    b = chess.Board(fen); M = b.piece_map(); att = {s: b.attackers(not p.color, s) for s, p in M.items()}; gua = {s: b.attackers(p.color, s) for s, p in M.items()}
    men = [s for s, p in M.items() if p.piece_type != 6]; hit = {s for s in men if att[s]}; pin = {s for s in men if b.is_pinned(M[s].color, s)}
    loose = {s for s in hit if not gua[s] or min(VAL[M[x].piece_type] for x in att[s]) < VAL[M[s].piece_type]}; sole = {}
    for s in hit:
        if len(gua[s]) == 1: g = next(iter(gua[s])); sole[g] = sole.get(g, 0) + 1
    r = [any(g in pin for s in hit for g in gua[s]), any(n > 1 for n in sole.values()), any(g in loose for s in hit for g in gua[s]), bool(pin), bool(loose)]
    return r + [not any(r)]
def main():
    L0 = [l.split('\t') for l in gzip.open(sys.argv[1], 'rt').read().splitlines()]; L1 = [l.split('\t') for l in gzip.open(sys.argv[2], 'rt').read().splitlines()]
    f0 = [l[1] for l in L0]; f1 = sorted({l[4] for l in L1}); ix = {f: i for i, f in enumerate(f1)}; assert len(f0) == 10000 and len(L1) == 31446 and len(f1) == 26065, (len(f0), len(L1), len(f1))
    k0, k1 = [np.array([kinds(f) for f in F]) for F in (f0, f1)]
    np.savez_compressed(sys.argv[3], recs=np.array([fen_rec(f) for f in f0 + f1]), t0=np.array([float(l[0]) for l in L0]), t1=np.array([float(l[3]) for l in L1]), node=np.array([ix[l[4]] for l in L1]), opening=np.array([int(l[0]) for l in L1]), k0=k0, k1=k1, kinds=np.array(KINDS))
    print('kind, share of M0 and of the M1 positions, %:', ', '.join(f'{n} {100 * a:.1f} {100 * b:.1f}' for n, a, b in zip(KINDS, k0.mean(0), k1.mean(0))))
if __name__ == '__main__': main()
