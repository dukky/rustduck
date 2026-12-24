import re,glob,math,collections
R=collections.defaultdict(dict)
for f in glob.glob('games/form*.log'):
    k=re.search(r'form(\d)',f)[1]
    for m in re.finditer(r'Finished game (\d+) \((\w+) vs \w+\): (\S+)',open(f).read()):
        s={'1-0':1,'0-1':0,'1/2-1/2':.5}.get(m[3]); 
        if s is None: continue
        s=s if m[2].startswith('form') else 1-s; R[k].setdefault((f,(int(m[1])-1)//2),[]).append(s)
for k in sorted(R):
    p=[sum(v)/2 for v in R[k].values() if len(v)==2]; n=len(p); mu=sum(p)/n; se=(sum((x-mu)**2 for x in p)/n/(n-1))**.5; e=lambda x:-400*math.log10(1/x-1)
    print('form',k,'games',2*n,'Elo %+.1f [%+.1f, %+.1f]'%(e(mu),e(mu-1.96*se),e(mu+1.96*se)))
