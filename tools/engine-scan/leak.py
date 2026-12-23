import json,sys; sys.path.insert(0,'.'); from uci import E
G=json.load(open('games60.json')); P=[(g['fen'],g['uci'][:k]) for g in G[300:310] for k in (6,40)]
def s(e,p): b,i=e.go('position fen '+p[0]+' moves '+' '.join(p[1]),'nodes 200000'); return b,[(x['depth'],x['score'],x['nodes']) for x in i]
bad=0
for th,opt in ((1,{}),):
    a=E('./base',{'Hash':64}); 
    for p in P[::-1]: s(a,p)
    for p in P:
        a.new(); x=s(a,p); f=E('./base',{'Hash':64}); y=s(f,p); f.quit(); bad+=x!=y
print('positions',len(P),'differ after ucinewgame vs new process:',bad)
