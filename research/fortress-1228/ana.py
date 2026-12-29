import json,random,collections
from first import longest
N=14400;R={'koivisto-9.0':3631,'seer-2.8.0':3641,'velvet-8.1.1':3648,'titan-1.1.0':3656,'icarus-1.0':3672,'rubichess-20240817':3692,'halogen-16':3721,'obsidian-16.0':3747,'plentychess-8.0.0':3773}
o=[json.loads(l) for l in open('out.jsonl')];rnd=random.Random(3);K=.00144
cnt=json.load(open('counts.json')) # opp -> [games, strong draws, losses]
print(collections.Counter((x.get('kind','err'),x.get('won')) for x in o))
def ci(v,scale):
    if not v: return 'none'
    n=len(v);b=sorted(sum(rnd.choices(v,k=n))/n for _ in range(2000));return '%.2f [%.2f, %.2f]'%(sum(v)/n*scale,b[50]*scale,b[1949]*scale)
dead=lambda x:sum(r==.5 for r,_ in x['A'])>=7
mean=lambda a:sum(r for r,_ in a)/len(a);fo=lambda a:sum(r==.5 and k>=20 for r,k in a)/len(a)
W=[x for x in o if x.get('kind')=='strong' and x['won']];print('won games',len(W),'called dead',sum(map(dead,W)))
A=[x for x in o if x.get('kind')=='adj'];print('adjudicated games played on',len(A),'both drawn',sum(all(r==.5 for r,_ in x['a']) for x in A),'mean score',sum(mean(x['a']) for x in A)/max(1,len(A)),[x['end'] for x in A if any(r!=1 for r,_ in x['a'])][:4])
for nm,ok in(('all',lambda p:True),('within 100',lambda p:p in R)):
    g=sum(v[0] for p,v in cnt.items() if ok(p));s=sum(v[1] for p,v in cnt.items() if ok(p));l=sum(v[2] for p,v in cnt.items() if ok(p))
    S=[x for x in o if x.get('kind')=='strong' and not x['won'] and ok(x['opp'])];L=[x for x in o if x.get('kind')=='weak' and ok(x['opp'])]
    raw=[(mean(x['fresh'])-.5) if dead(x) and x.get('fresh') else 0. for x in S]
    print(nm,'games',g,'strong draws',s,'measured',len(S),'dead',sum(map(dead,S)),'| gain/game raw',ci(raw,1),'| Elo raw',ci(raw,s/g/K),'| Elo clipped at 0',ci([max(0,v) for v in raw],s/g/K),'| all turned to wins',round(.5*s/g/K,2))
    for f in L: f['fw']=.5*(fo(f['fresh'])-fo(f['base'])) if 'fresh' in f else 0.
    print('   losses',l,'measured',len(L),'| Elo fortress',ci([f['fw'] for f in L],l/g/K),'| clipped',ci([max(0,f['fw']) for f in L],l/g/K),'| fresh fortress rate',ci([fo(f['fresh']) if 'fresh' in f else 0 for f in L],1))
D=[x for x in o if x.get('kind')=='strong' and not x['won'] and dead(x)]
def cls(f):
    import chess
    b=chess.Board(f);w=b.pieces(1,1);k=b.pieces(1,0);lock=sum(1 for s in w if s+8 in k);pc=chess.popcount(b.occupied&~b.pawns&~b.kings)
    B=[list(b.pieces(3,c)) for c in(1,0)];ob=len(B[0])==len(B[1])==1 and (chess.square_file(B[0][0])+chess.square_rank(B[0][0])+chess.square_file(B[1][0])+chess.square_rank(B[1][0]))%2
    free=len(w)+len(k)-2*lock
    return ('locked chain >=4 pairs' if lock>=4 else 'opposite bishops' if ob else 'rook ending' if b.rooks and not(b.queens|b.knights|b.bishops) else 'queen ending' if b.queens and not(b.rooks|b.knights|b.bishops) else '<=8 pieces other' if chess.popcount(b.occupied)<=8 else 'other')
print(collections.Counter(cls(x['mid']) for x in D))
for c in sorted({cls(x['mid']) for x in D}): print('  ',c,'mean gain',ci([mean(x['fresh'])-.5 if x.get('fresh') else 0. for x in D if cls(x['mid'])==c],1))
print('locked:',[x['mid'] for x in D if cls(x['mid']).startswith('locked')][:6])
P=[json.loads(l) for l in open('pass3.jsonl')];print('PASS3',len(P),'errors',[x['err'] for x in P if 'err' in x][:2],'dead at 10th',sum(x.get('dead',0) for x in P),'never dead',sum('never' in x for x in P))
for nm,ok in(('all',lambda p:True),('within 100',lambda p:p in R)):
    g=sum(v[0] for p,v in cnt.items() if ok(p));s=sum(v[1] for p,v in cnt.items() if ok(p))
    y=[z for z in P if 'err' not in z and ok(z['opp'])];d=[mean(z['fresh'])-mean(z['base']) if 'fresh' in z else 0. for z in y]
    print(nm,'n',len(y),'Elo',ci(d,s/g/K),'clipped',ci([max(0,v) for v in d],s/g/K),'alt-.5',ci([max(0,mean(z['fresh'])-.5) if 'fresh' in z else 0. for z in y],s/g/K),'| per game: base',ci([mean(z['base']) for z in y if 'base' in z],1),'alt',ci([mean(z['fresh']) for z in y if 'base' in z],1))
L=[x for x in o if x.get('kind')=='weak' and 'fresh' in x];print('weak any-draw score: choice',ci([mean(x['fresh']) for x in L],1),'game move',ci([mean(x['base']) for x in L],1))
