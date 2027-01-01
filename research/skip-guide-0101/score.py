# score.py FILES : Elo of 'cand' with 95% by pair of games
import sys,re,math
for f in sys.argv[1:]:
    t=open(f,errors='ignore').read(); R={}
    for g in t.split('[Event ')[1:]:
        h=dict(re.findall(r'\[(\w+) "([^"]*)"\]',g)); r={'1-0':1,'0-1':0,'1/2-1/2':.5}.get(h.get('Result'))
        if r is not None: R.setdefault(h['Round'].split('.')[0],[]).append(r if h['White']=='cand' else 1-r)
    p=[sum(x)/2 for x in R.values() if len(x)==2]; n=len(p)
    if n<2: continue
    m=sum(p)/n; s=(sum((x-m)**2 for x in p)/(n-1)/n)**.5; e=lambda x:-400*math.log10(1/min(max(x,1e-4),1-1e-4)-1)
    print(f'{f:28} {2*n:5} games {e(m):+6.1f} [{e(m-1.96*s):+6.1f}, {e(m+1.96*s):+6.1f}]')
