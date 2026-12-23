"""Moves whose depth is far below the neighbouring moves of the same engine (search stalls)."""
import sys,collections,statistics as st; from pgnscan import games
base,inc=float(sys.argv[1]),float(sys.argv[2]); C=collections.Counter(); ex=[]; T=collections.defaultdict(list)
for f in sys.argv[3:]:
    for gi,(h,ms) in enumerate(games(f)):
        stm=1 if ' b ' in h['FEN'] else 0; names=[h['White'],h['Black']]
        for s in (0,1):
            nm='rd' if names[s].startswith('rust') else 'opp'
            e=[(d,t,v,i) for i,(mv,v,d,t) in enumerate(ms) if (i+stm)&1==s and v is not None]
            for k in range(3,len(e)-3):
                med=st.median([x[0] for x in e[k-3:k]+e[k+1:k+4]]); mt=st.median([x[1] for x in e[k-3:k]+e[k+1:k+4]])
                dd=e[k][0]-med; C[nm,'n']+=1
                for q in (3,4,5,6): 
                    if dd<=-q: C[nm,q]+=1
                    if dd<=-q and e[k][1]>=mt: C[nm,q,'slow']+=1
                if dd<=-5 and e[k][1]>=mt and nm=='rd': ex.append((dd,e[k],mt,f[-22:],gi,h['FEN'],e[k][3]))
for nm in ('rd','opp'): print(nm,C[nm,'n'],*['below %d: %.2f%% (time>=median %.2f%%)'%(q,100*C[nm,q]/C[nm,'n'],100*C[nm,q,'slow']/C[nm,'n']) for q in (3,4,5,6)])
ex.sort(key=lambda x:x[0]); print(len(ex)); print(*ex[:15],sep='\n')
