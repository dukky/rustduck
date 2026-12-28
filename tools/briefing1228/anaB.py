import json,glob,sys
import numpy as np
P=lambda x:1/(1+np.exp(-np.clip(x,-3000,3000)/300)); r0=np.random.default_rng(1)
D=[]
for f in sorted(glob.glob('B[0-9]*.json')):
    for l in open(f):
        try: D.append(json.loads(l))
        except ValueError: pass
seen=set(); D=[d for d in D if not (d['i'] in seen or seen.add(d['i']))]
print(len(D),'positions, one a line; at least two moves within 5/10/20 of the best by 1M nodes: ',end='')
print(' / '.join('%.0f%%'%(100*np.mean([sum(a>=d['A'][0][0]-m for a,_ in d.get('A',[]))>=2 for d in D])) for m in(5,10,20)))
OPP=['n5','n25','n100','o25','o100']
def us(c,x,half=None):
    'our expected score after answer x: each judge apart, or both'
    v=[z for z in c['val'].get(x,[]) if z is not None]
    if len(v)<2: return P(c['B'])      # game over after the answer or no score: the move's own value
    return P(-v[half]) if half is not None else (P(-v[0])+P(-v[1]))/2
rows=[];G=[]
def feats(d,c):
    L=c['log']; b=[x[2] for x in L]; q=np.array(c['q'],float); s=[-x[1] for x in L]
    n=lambda t:np.mean(q>=q[0]-t); k=lambda t:min(10,(q>=q[0]-t).sum())
    late=[i for i in range(1,len(b)) if b[i]!=b[i-1]]
    big=c['log'][-1][2]; i10=next((x[2] for x in L if x[0]>=8),b[-1])
    men=sum(ch.isalpha() for ch in d['pos'].split()[2]);
    return [k(10),k(25),k(50),min(300,q[0]-q[1]) if len(q)>1 else 300,min(300,q[0]-q[2]) if len(q)>2 else 300,len(q),len(late),len([i for i in late if L[i][0]>=8]),(max(late) if late else 0)/len(b),float(i10!=big),float(c['qbest']!=big),
        s[-1]-s[0],abs(s[-1]-s[0]),s[-1]-s[len(s)//2],np.std(s[len(s)//2:]),c['A'],abs(c['A']),men,d['legal'],c['A']-(-q[0]),d['i']//8%8]
for d in D:
    c=[x for x in d['c'] if x['log'] and x['val'] and all(y in x['val'] for z in x['an'].values() for y in z)]
    if len(c)<2: continue
    g=len(G); G.append(d['i'])
    for x in sorted(c,key=lambda x:-x['A']):
        big=x['log'][-1][2]; w={}
        for o in OPP:
            a=x['an'][o]; h=len(a)//2
            w[o]=[np.mean([us(x,y) for y in a]),np.mean([us(x,y,0)-us(x,big,0) for y in a[::2]]),np.mean([us(x,y,1)-us(x,big,1) for y in a[1::2]])]
        w['both100']=[(p+q)/2 for p,q in zip(w['n100'],w['o100'])]; w['best']=[us(x,big)]*3
        rows.append((g,x['A'],x['B'],feats(d,x),w))
g=np.array([x[0] for x in rows]); A=np.array([x[1] for x in rows],float); Bv=np.array([x[2] for x in rows],float); F=np.array([x[3] for x in rows],float); N=len(G)
first=np.r_[True,g[1:]!=g[:-1]]; ix=np.split(np.arange(len(g)),np.where(first)[0][1:])
W=r0.integers(0,N,(3000,N))
def ci(x): b=np.asarray(x)[W].mean(1); return '%+.3f [%+.3f, %+.3f]'%(100*np.mean(x),*(100*np.percentile(b,[2.5,97.5])))
print(N,'with two or more judged moves within 22;',len(g),'moves. All figures below: hundredths of a point of expected score.')
print('\n1. LOSS OF THE ANSWER and how far it is a property of the move')
for o in OPP:
    h1=np.array([x[4][o][1] for x in rows]); h2=np.array([x[4][o][2] for x in rows]); dm=lambda x:x-np.array([x[i].mean() for i in ix])[g]
    a,b=dm(h1),dm(h2); dof=len(g)-N; cov=(a*b).sum()/dof
    print(f'  {o:5s} mean loss {100*np.mean((h1+h2)/2):.3f}; between moves of one position: signal sd {100*np.sign(cov)*abs(cov)**.5:.3f}, observed sd of a half {100*((a*a+b*b).sum()/2/dof)**.5:.3f}, correlation of halves {(a@b)/((a@a)*(b@b))**.5:+.2f}')
from sklearn.ensemble import HistGradientBoostingRegressor as HR
fold=r0.permutation(N)%5
def forecast(y,X,seed=0):
    p=np.zeros(len(y))
    for k in range(5):
        te=fold[g]==k; tr=~te; m=X[tr].mean(0); s=X[tr].std(0)+1e-9; Z=(X-m)/s; w=np.linalg.solve(Z[tr].T@Z[tr]+100*np.eye(Z.shape[1]),Z[tr].T@(y[tr]-y[tr].mean()))
        p[te]=.5*(Z[te]@w)+.5*HR(max_iter=60,learning_rate=.05,max_leaf_nodes=8,min_samples_leaf=40,l2_regularization=10,random_state=seed).fit(X[tr],y[tr]).predict(X[te])+.5*y[tr].mean()
    return p
sim={o:np.array([(x[4][o][1]+x[4][o][2])/2 for x in rows]) for o in OPP}
def play(score,o,mar,cost=1.):
    'gain a position of taking the move with the best own value + forecast, against the best by value alone; settled by the answer actually given'
    out=np.zeros(N); ch=0
    for j,i in enumerate(ix):
        c=i[A[i]>=A[i[0]]-mar]
        k=c[np.argmax(cost*P(A[c])+score[c])]; out[j]=rows[k][4][o][0]-rows[i[0]][4][o][0]; ch+=k!=i[0]
    return out,ch/N
share=N/len(D)
print('\n2-3. CHOICE BY FORECAST, net gain a choice position (x%.2f for a move of a game), by opponent and margin'%share)
for o in OPP:
    y=sim[o]; p=forecast(y,F); sh=y.copy()
    for i in ix: pass
    perm=r0.permutation(len(y)); ps=forecast(y[perm],F)
    corr=np.corrcoef(p,y)[0,1]; dm=lambda x:x-np.array([x[i].mean() for i in ix])[g]; cw=np.corrcoef(dm(p),dm(y))[0,1]
    print(f'  opponent {o}: forecast against loss r {corr:+.2f}, within a position {cw:+.2f}; shuffled {np.corrcoef(ps,y)[0,1]:+.2f}')
    own={'n5':'n25','n25':'n5','n100':'n25','o25':'n25','o100':'n100'}[o]
    for mar in(5,10,20):
        a,c1=play(p,o,mar); b,c2=play(ps,o,mar); s,c3=play(sim[own],o,mar); s2,_=play(sim[own]*.3,o,mar)
        print(f'     margin {mar:2d}: forecast {ci(a)} (changes {100*c1:.0f}%); shuffled {ci(b)}; own trial answers ({own}) {ci(s)}; damped {ci(s2)}')
print('\nCEILING: the answer known in advance (same answers choose and settle: flattering)')
for o in OPP: print('  ',o,[ci(play(np.array([x[4][o][0] for x in rows])-P(A),o,m)[0]) for m in(5,10,20)])
print('CEILING, honest half: chosen on one half of the runs and one judge, settled on the other')
for o in OPP:
    h1=np.array([x[4][o][1] for x in rows]);
    r=[]
    for m in(5,10,20):
        out=np.zeros(N)
        for j,i in enumerate(ix):
            c=i[A[i]>=A[i[0]]-m]; k=c[np.argmax(P(A[c])+h1[c])]; out[j]=(P(Bv[k])+rows[k][4][o][2])-(P(Bv[i[0]])+rows[i[0]][4][o][2])
        r.append(ci(out))
    print('  ',o,r)
print('PLANTED: +2 points of loss where feature 0 is above its median: must be found')
y=sim['n100']+.02*(F[:,0]>np.median(F[:,0])); p=forecast(y,F); out=np.zeros(N)
for j,i in enumerate(ix): k=i[np.argmax(P(A[i])+p[i])]; out[j]=(rows[k][4]['n100'][0]+y[k]-sim['n100'][k])-(rows[i[0]][4]['n100'][0]+y[i[0]]-sim['n100'][i[0]])
print('  ',ci(out)); print('\nPER MOVE OF A GAME (all sampled positions, choice or not), forecast; and the same choices if the opponent answers best')
n0=len(D); W0=r0.integers(0,n0,(3000,n0))
def ciall(x):
    y=np.zeros(n0); y[:N]=x; b=y[W0].mean(1); return '%+.3f [%+.3f, %+.3f]'%(100*y.mean(),*(100*np.percentile(b,[2.5,97.5])))
for o in ['n5','n25','n100','o25','o100','both100']:
    y=np.array([(x[4][o][1]+x[4][o][2])/2 for x in rows]); ps=[forecast(y,F,seed=q) for q in range(3)]; p=sum(ps)/3
    for m in(10,20):
        a,_=play(p,o,m); b,_=play(p,'best',m); h=np.array([x[4][o][1] for x in rows]); hz=np.zeros(N)
        for j,i in enumerate(ix):
            c=i[A[i]>=A[i[0]]-m]; k=c[np.argmax(P(A[c])+h[c])]; hz[j]=(P(Bv[k])+rows[k][4][o][2])-(P(Bv[i[0]])+rows[i[0]][4][o][2])
        print(f'  {o:7s} margin {m}: gain {ciall(a)}; against best answers {ciall(b)}; from its mistakes {ciall(a-b)}; honest ceiling {ciall(hz)}')
print('BDONE')
