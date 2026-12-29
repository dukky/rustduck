import json
def longest(g,mine,T,minp=6):
    best=(0,None);c=0;st=None
    for i,p in enumerate(g['pl']):
        if p[3]!=mine or p[2] is None: continue
        if p[2]>=T and p[4]>=minp:
            if c==0: st=i
            c+=1
            if c>best[0]: best=(c,st)
        else: c=0
    return best
