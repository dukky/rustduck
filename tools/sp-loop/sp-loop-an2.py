import sys,statistics as st
P="entry ttprobe evcache net corr pre gen next prune make chk lmr undo tail bufs maps capsee scoreq seeq mkpush mkpref delta retain".split()
L=len(P)
def load(f):
    d={};c=0
    for l in open(f):
        w=l.split()
        if w[1]=='switch': c=float(w[2])
        elif w[0]=='prof' and w[1]!='kind': d[(w[1],w[2])]=list(map(int,w[3:]))
    return c,d
def get(name,path):
    runs=[load(f'slo/out.{name}.{path}.{r}') for r in (1,2,3)]; sc=st.median(r[0] for r in runs); D={}
    for k,v in runs[0][1].items():
        cy=[max(0,st.median(r[1][k][4+i] for r in runs)-sc*v[4+L+i]) for i in range(L)]
        D[k]=(v[0],v[1],v[2],cy,v[4+2*L:])
    return D
def show(D,sel,label,T):
    s=[d for k,d in D.items() if sel(k)]
    n=sum(d[0] for d in s)
    if not n: return
    cy=[sum(d[3][i] for d in s) for i in range(L)]
    u=[sum(d[4][i] for d in s)/n for i in range(6)]
    print(f'{label:22}{100*n/N:6.1f}{100*sum(cy)/T:6.1f}{sum(cy)/n:7.0f} made {sum(d[1] for d in s)/n:.1f} capl {u[0]:.1f} ql {u[1]:.1f} qsc {u[2]:.1f} qpick {u[3]:.1f} qsrch {u[4]:.1f} | '+' '.join(f'{p}:{x/n:.0f}' for p,x in zip(P,cy) if x>.02*sum(cy)))
if __name__=='__main__':
  for path in ('avx512','avx2'):
    D=get(sys.argv[1],path); T=sum(sum(d[3]) for d in D.values()); N=sum(d[0] for d in D.values())
    print(f'\n== {path} {T/N:.0f} tsc/node'); 
    tot=[sum(d[3][i] for d in D.values()) for i in range(L)]
    print(' '.join(f'{p}:{100*x/T:.1f}' for p,x in sorted(zip(P,tot),key=lambda z:-z[1])))
    for kd in "qs qs-chk razor-qs d1 d2 d3 d4-6 d7+ pv".split(): show(D,lambda k:k[0]==kd,kd,T)
    print()
    for e in "tt standpat/rfp nomoves cut-1st cut-later faillow-0made faillow-1+ exact".split(): show(D,lambda k:k[1]==e,e,T)
    print()
    for k in sorted(D,key=lambda k:-sum(D[k][3]))[:16]: show(D,lambda x:x==k,'/'.join(k),T)
