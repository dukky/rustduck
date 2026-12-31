import sys,numpy as np
a=np.array([[float(x) for x in l.split()[1:]] for f in sys.argv[1:] for l in open(f)]);n=len(a);L=a[:,0::3];N=a[:,1::3];F=a[:,2::3]
rng=np.random.default_rng(1)
def st(i):
    l=L[i].mean(0);m=np.log(N[i]).mean(0);f=np.interp(m[3:],m[:3],l[:3]);return l,m,l[3:]-f
l,m,x=st(np.arange(n));b=np.array([np.r_[st(i)[2],(st(i)[0][3]-st(i)[0][4])] for i in (rng.integers(0,n,n) for _ in range(1000))]);q=np.percentile(b,[2.5,97.5],axis=0)
print(n,'trees'); [print(f'{k:8} loss {l[j]:.4f} nodes {np.exp(m[j]):9.0f} audit share {F[:,j].sum()/N[:,j].sum():.2f}') for j,k in enumerate(['d','d+1','d+2','audit','random'])]
print(f'audit  minus plain line at equal nodes {x[0]:+.4f} [{q[0,0]:+.4f}, {q[1,0]:+.4f}]');print(f'random minus plain line at equal nodes {x[1]:+.4f} [{q[0,1]:+.4f}, {q[1,1]:+.4f}]');y=np.log(N[:,3:]-F[:,3:]).mean(0);f=np.interp(y,m[:3],l[:3]);print(f'leaf searches free: nodes {np.exp(y[0]):.0f} / {np.exp(y[1]):.0f}, audit {l[3]-f[0]:+.4f}, random {l[4]-f[1]:+.4f}')
print(f'audit minus random, not at equal nodes {l[3]-l[4]:+.4f} [{q[0,2]:+.4f}, {q[1,2]:+.4f}]')
