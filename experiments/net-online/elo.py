import re,sys,math
for p in sys.argv[1:]:
    r={}
    for l in open(p):
        m=re.match(r"Finished game (\d+) \((\w+) vs \w+\): (\S+)",l)
        if m:
            s={"1-0":1,"0-1":0,"1/2-1/2":.5}.get(m[3])
            if s is None: continue
            r[int(m[1])]=s if m[2]=="a" else 1-s
    pr=[r[i]+r[i+1] for i in range(1,max(r)+1,2) if i in r and i+1 in r]
    n=len(pr); mu=sum(pr)/n/2; sd=math.sqrt(sum((x/2-mu)**2 for x in pr)/(n-1)/n)
    e=lambda x:-400*math.log10(1/min(max(x,1e-3),.999)-1)
    print(p,n,"pairs",[pr.count(k/2) for k in range(5)],"Elo %.1f [%.1f, %.1f]"%(e(mu),e(mu-1.96*sd),e(mu+1.96*sd)))
