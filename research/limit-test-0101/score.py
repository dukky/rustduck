import re,math,collections,sys
for f in sys.argv[1:]:
    r=collections.defaultdict(list)
    for g in open(f).read().split('[Event ')[1:]:
        h=dict(re.findall(r'\[(\w+) "(.*?)"\]',g));s={'1-0':1,'0-1':0,'1/2-1/2':.5}.get(h.get('Result'))
        if s is not None: r[h['Round'].split('.')[0]].append(s if h['White']=='cand' else 1-s)
    P=[0]*5
    for v in r.values():
        if len(v)==2: P[int(2*sum(v))]+=1
    n=sum(P); mu=sum(i/4*p for i,p in enumerate(P))/n;sd=(sum((i/4-mu)**2*p for i,p in enumerate(P))/n)**.5
    e=lambda x:-400*math.log10(1/min(max(x,.001),.999)-1)
    print('%-26s %5d games %7.1f [%.1f, %.1f] %s'%(f.split('/')[-1][:-4],2*n,e(mu),e(mu-1.96*sd/n**.5),e(mu+1.96*sd/n**.5),P),flush=True)
