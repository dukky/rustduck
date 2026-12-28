import sys,glob,math,numpy as np
# la.py prefix half(0 even,1 odd,2 all) arm names...   (o arms named o0.5 etc.)
rng=np.random.default_rng(2); pre,half=sys.argv[1],int(sys.argv[2]); A=sys.argv[3:]
D=[]
for f in glob.glob(pre+'.*.txt'):
    for l in open(f):
        p=l.split()
        if len(p)!=1+4*len(A) or (half<2 and int(p[0])%2!=half): continue
        D.append([[float(p[1+4*a+1])*100,float(p[1+4*a+2]),float(p[1+4*a+3])] for a in range(len(A))])
D=np.array(D); N=len(D); print('positions',N)
os_=[i for i,a in enumerate(A) if a[0]=='o' and a[1:].replace('.','').isdigit()]
xs=np.log2(np.array([float(A[i][1:]) for i in os_])); o1=[i for i in os_ if A[i]=='o1'][0]
boot=[rng.integers(0,N,N) for _ in range(1000)]
def ratio(M,a):
    # nodes of the arm over the nodes an ordinary search needs for the same loss (line through the ordinary arms)
    s,c=np.polyfit(xs,M[os_,0],1); return M[a,1]/1e5/2**((M[a,0]-c)/s)
for a,n in enumerate(A):
    M=D.mean(0); b=[ratio(D[i].mean(0),a) for i in boot]; d=D[:,a,0]-D[:,o1,0]; bd=[d[i].mean() for i in boot]
    print('%-22s loss %.3f nodes %6.0f tree %5.0f | minus o1 %+.3f [%+.3f,%+.3f] | node ratio %.2f [%.2f,%.2f]'%(n,M[a,0],M[a,1],M[a,2],d.mean(),*np.percentile(bd,[2.5,97.5]),ratio(M,a),*np.percentile(b,[2.5,97.5])))
