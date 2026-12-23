"""Nodes to depth over consecutive moves of saved games. usage: ttd.py OUT ENGINE HASH NODES GAME0 NGAMES MOVES"""
import sys,json; sys.path.insert(0,'.'); from uci import E
out,exe,h,nodes,g0,n,mv=sys.argv[1],sys.argv[2],*map(int,sys.argv[3:8])
G=json.load(open('games60.json')); e=E(exe,{'Hash':h}); R=[]
import os; scan=os.environ.get('SCAN_SHADOW'); tot={}
if scan: e.w('scan')
for gi in range(g0,g0+n):
    g=G[gi]; e.new(); k=0
    for i,x in enumerate(g['info']):
        if x[0]!=g['rs']: continue
        k+=1
        if k>mv: break
        bm,inf=e.go(f"position fen {g['fen']} moves "+' '.join(g['uci'][:i]),f'nodes {nodes}')
        d={}
        for q in inf:
            if not q.get('bound'): d[q['depth']]=q['nodes']
        R.append([gi,i,bm,d,inf[-1]['score'],inf[-1]['time']])
        json.dump(R,open(out,'w'))
    if scan:
        e.w('scan'); l=[x for x in e.until('info string scan eval')][-1]
        for kv in l.split()[3:]: a,b=kv.split('='); tot[a]=tot.get(a,0)+int(b)
        json.dump(tot,open(out+'.scan','w'))
