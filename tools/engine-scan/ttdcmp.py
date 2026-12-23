"""ttdcmp.py BASE OTHER...: nodes to the deepest depth both reached, OTHER / BASE, geometric mean +- 1 s.e.; bootstrap by position"""
import sys,json,math
def L(f): return {(r[0],r[1]):({int(k):v for k,v in r[3].items()},r[2],r[4]) for r in json.load(open(f))}
b=L(sys.argv[1])
for f in sys.argv[2:]:
    o=L(f); x=[]; same=0; n=0; dd=[]
    for k in b:
        if k not in o: continue
        c=[d for d in b[k][0] if d in o[k][0] and d>=8]
        if not c: continue
        d=max(c); x.append(math.log(o[k][0][d]/b[k][0][d])); same+=b[k][1]==o[k][1]; n+=1; dd.append(max(o[k][0])-max(b[k][0]))
    m=sum(x)/n; s=math.sqrt(sum((y-m)**2 for y in x)/(n-1)/n)
    print('%-22s n %d nodes ratio %.3f (%.3f..%.3f) same move %.0f%% final depth %+.2f'%(f,n,math.exp(m),math.exp(m-2*s),math.exp(m+2*s),100*same/n,sum(dd)/n))
