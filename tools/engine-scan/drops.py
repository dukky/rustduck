"""Eval falls and unconverted advantages, both engines, from fastchess PGNs."""
import sys, collections; from pgnscan import games
base, inc = float(sys.argv[1]), float(sys.argv[2])
C=collections.Counter(); G=collections.Counter(); peak=collections.defaultdict(collections.Counter)
loss=[]; cal=collections.defaultdict(lambda:[0,0.])
for f in sys.argv[3:]:
    for gi,(h, ms) in enumerate(games(f)):
        stm = 1 if ' b ' in h['FEN'] else 0; names=[h['White'],h['Black']]
        R={'1-0':1,'0-1':0,'1/2-1/2':.5}[h['Result']]
        pc=sum(c.isalpha() for c in h['FEN'].split()[0]); pcs=[]
        ev={0:[],1:[]}; clk=[base+inc]*2
        for i,(mv,v,d,t) in enumerate(ms):
            if 'x' in mv: pc-=1
            s=(i+stm)&1; ev[s].append((v,d,t,i,mv,pc,clk[s])); clk[s]+=inc-t
        for s in (0,1):
            nm='rd' if names[s].startswith('rust') else 'opp'; r=R if s==0 else 1-R
            e=[x for x in ev[s] if x[0] is not None]
            G[nm]+=1
            for x in e:
                b=max(-6,min(6,round(x[0]*2)))/2; c=cal[nm,b]; c[0]+=1; c[1]+=r
            for th in (1.5,2.5,4):
                if any(x[0]>=th for x in e):
                    peak[nm,th]['n']+=1; peak[nm,th][r]+=1
            for a,b in zip(e,e[1:]):
                if abs(a[0])<4 and a[0]-b[0]>=1: C[nm,'fall>=1']+=1; C[nm,'moves<4']+=1
                elif abs(a[0])<4: C[nm,'moves<4']+=1
                if abs(a[0])<4 and a[0]-b[0]>=.5: C[nm,'fall>=.5']+=1
                if abs(a[0])<4 and b[0]-a[0]>=1: C[nm,'rise>=1']+=1
            if r==0: # biggest single fall while > -2
                k=max(((a[0]-b[0],b,a) for a,b in zip(e,e[1:]) if a[0]>-2),default=None,key=lambda z:z[0])
                if k: loss.append((nm,)+k+(f,gi))
print(dict(G)); 
for nm in ('rd','opp'):
    m=C[nm,'moves<4']; print(nm,'falls>=1: %.2f%%'%(100*C[nm,'fall>=1']/m),'>=.5: %.2f%%'%(100*C[nm,'fall>=.5']/m),'rises>=1 %.2f%%'%(100*C[nm,'rise>=1']/m), 'moves',m)
    for th in (1.5,2.5,4): p=peak[nm,th]; print('   reached',th,'games',p['n'],'won',p[1],'drew',p[.5],'lost',p[0])
    print('   score by eval', *['%+.1f:%.2f(%d)'%(b,cal[nm,b][1]/cal[nm,b][0],cal[nm,b][0]) for b in [x/2 for x in range(-6,7)]])
    L=[x for x in loss if x[0]==nm]; bins=collections.Counter()
    for x in L:
        d=x[1]; bins['gradual <.5' if d<.5 else '.5-1' if d<1 else '1-2' if d<2 else '>=2']+=1
    print('   losses',len(L),'largest single fall',dict(bins))
    big=[x for x in L if x[1]>=1]
    print('   falls>=1: pieces<=10 %d, <=16 %d, more %d; clock at fall < 5 incs: %d of %d'%(sum(x[2][5]<=10 for x in big),sum(10<x[2][5]<=16 for x in big),sum(x[2][5]>16 for x in big),sum(x[2][6]<5*inc for x in big),len(big)))
