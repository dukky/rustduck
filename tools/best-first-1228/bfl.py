import sys,glob,math
pre=sys.argv[1]; arms=open(sys.argv[2]).read().split(); R=[l.split() for f in sorted(glob.glob(pre+'?.txt')) for l in open(f)]
R=[r for r in R if len(r)==1+4*len(arms)]
def ci(x):
    n=len(x);m=sum(x)/n;s=math.sqrt(sum((v-m)**2 for v in x)/n/n);return '%+.3f [%+.3f, %+.3f]'%(m,m-1.96*s,m+1.96*s)
print('positions',len(R)); L=[[100*float(r[2+4*k]) for r in R] for k in range(len(arms))]
for k,a in enumerate(arms): print('%-20s loss %.3f  minus ordinary %s  other move %4.1f%% nodes %d tree %.0f'%(a,sum(L[k])/len(R),ci([x-y for x,y in zip(L[k],L[0])]),100*sum(r[1+4*k]!=r[1] for r in R)/len(R),sum(int(r[3+4*k]) for r in R)/len(R),sum(int(r[4+4*k]) for r in R)/len(R)))
