import numpy as np,sys
S=sys.argv[1]
A=dict(wait=13.6,add=6.9,num=5.1); rowp=25.6; upd=13.0; k=37.3/(rowp+upd)
def frac(c):  # c rows: full,updates,rows per scheme
    return 1-c[:,0]/c[0,0],1-c[:,1]/c[0,1],1-c[:,2]/c[0,2]
names=[('none',0)]+[(r,R) for r in('both','standpat','rfp','both+look') for R in(0,10,25,50,100,200)]
rng=np.random.default_rng(1)
def gain(c,X):
    e,u,r=frac(c); work=(rowp*r+upd*u)/(rowp+upd)
    return work,(work*(37.3+X)-2)/(100+X)*100
for n in('30000','250000'):
    P=np.array([[list(map(int,x.split())) for x in l.split('\t')] for l in open(f'{S}/n{n}.pos')])
    P=np.diff(np.concatenate([np.zeros_like(P[:1]),P]),axis=0); c=P.sum(0)
    b=[P[rng.integers(0,len(P),len(P))].sum(0) for _ in range(500)]
    B={X:np.percentile([gain(x,X)[1] for x in b],[2.5,97.5],axis=0) for X in(0,10,35)}
    e,u,r=frac(c)
    print('nodes',n,'rows/update',c[0,2]/c[0,1],'\nscheme R evals updates rows work | ceiling% today, +10, +35')
    for i,(a,R) in enumerate(names):
        if i: print(f'{a:10s}{R:4d} {e[i]*100:5.1f} {u[i]*100:5.1f} {r[i]*100:5.1f} {gain(c,0)[0][i]*100:5.1f} |',*(f'{gain(c,X)[1][i]:5.1f} [{B[X][0][i]:.1f},{B[X][1][i]:.1f}]' for X in(0,10,35)))
lab=np.frombuffer(open(f'{S}/val.lab','rb').read(),dtype=[('s','<i2'),('w','<f4'),('k','u1')])
v=np.fromfile(f'{S}/n30000.val','<i4').reshape(-1,3).astype(float); old=np.fromfile(f'{S}/old.val','<i4').astype(float)
sg=lambda x:1/(1+np.exp(-x/400)); t=.5*lab['w']+.5*sg(lab['s'].astype(float))
full=v[:,0]; men=lab['k']; bk=np.minimum((men-2)*8//32,7); half=np.arange(len(t))<len(t)//2; te=~half
loss=lambda p:((sg(p)-t)[te]**2).mean()
print('val loss full',loss(full),'n',te.sum())
cal={}
for nm,x in(('no sums',v[:,1]),('mean sums',v[:,2]),('old net (pieces only)',old)):
    y=x.copy(); co=[]
    for b in range(8):
        m=half&(bk==b)&(abs(full)<1500); a=np.polyfit(x[m],full[m],1) if m.sum()>50 else (1,0); co.append(a); y[bk==b]=np.polyval(a,x[bk==b])
    cal[nm]=co; d=(full-y)/2; q=np.percentile(abs(d[te]),[50,80,95])
    print(f'{nm}: loss raw {loss(x):.6f} fitted {loss(y):.6f}; |corr| cp 50/80/95%',q.round(0))
    print('  by men 2-8,9-14,15-20,21-26,27-32:',[np.percentile(abs(d[te&(men>=l)&(men<=h)]),[50,80,95]).round(0).tolist() for l,h in((2,8),(9,14),(15,20),(21,26),(27,32))])
    print('  clamp R: loss above full, share of base-to-full step lost, positions clamped')
    for R in(10,25,50,100,200):
        p=y+np.clip(full-y,-2*R,2*R); print(f'   {R:4d} {loss(p)-loss(full):+.6f} {(loss(p)-loss(full))/(loss(y)-loss(full))*100:5.0f}% {(abs(d[te])>R).mean()*100:5.1f}%')
co=np.array(cal['mean sums'])
L=np.fromfile(f'{S}/n250000.log',dtype=[('k','u1'),('c','u1'),('m','u1'),('h','u1'),('f','<i2'),('b','<i2'),('s','<i2')])
b=np.minimum((L['m'].astype(int)-2)*8//32,7); y=co[b,0]*L['b']+co[b,1]/2; d=L['f']-y; kn=['look','quiescence','rfp-eligible','other','root']
print('search positions, mean-sum base fitted on val; |corr| 50/80/95')
for k in range(4):
    for c in(0,1):
        m=(L['k']==k)&(L['c']==c)
        if m.sum()>50: print(f' {kn[k]:13s} cut={c} n={m.sum():7d}',np.percentile(abs(d[m]),[50,80,95]).round(0), 'slack 25/50/75',np.percentile(L['s'][m],[25,50,75]))
for l,h in((2,8),(9,14),(15,20),(21,26),(27,32)):
    m=(L['m']>=l)&(L['m']<=h); print('  men',l,h,m.sum(),np.percentile(abs(d[m]),[50,80,95]).round(0))
m=(L['c']==1)&(L['k']!=0); ok=(L['k']==1)|(L['k']==2)
print('cuts settled, share of SP/RFP-eligible evals: R, by full-R, by this base-R')
for R in(0,10,25,50,100,200):
    s=L['s'].astype(float); cl=np.clip(d,-R,R); print(R,((s>=R)&m).sum()/len(L), ((s-d-R>=0)&ok).sum()/len(L), 'of which wrong if unclamped',((s-d-R>=0)&ok&(s<0)).sum()/len(L))
print('full val loss',((sg(full)-t)**2).mean(),'old',((sg(old)-t)**2).mean())
print('certified with base = full - clip(corr): R, share; as a fraction of full-R')
for R in(10,25,50,100,200):
    s=L['s'].astype(float); x=((s-np.clip(d,-R,R)-R>=0)&ok).mean(); print(R,round(x,3),round(x/((s>=R)&ok).mean(),2))
mix=(full+np.polyval((1,0),old))/2; print('average of the two nets, loss',loss(mix),'against',loss(full))
for n in('30000','250000'):
    P=np.array([[list(map(int,x.split())) for x in l.split('\t')] for l in open(f'{S}/n{n}.pos')])[-1]; e,u,r=frac(P)
    for nm,i in(('both R50',4),('both+look R50',22)):
        w=(20.5*r[i]+13.7*u[i]+4.9*e[i])
        print(n,nm,names[i],'other split, 39.1 with the 512 columns:',round(w-2,1),'+35:',round((w*(74.1/39.1)-2)/1.35,1))
