# If the size of each leaf's spread were known exactly, how well could it match the size of the realised error?
import glob,math,numpy as np
rng=np.random.default_rng(5)
w=np.array(list(map(float,open('fore2.txt').read().split('\n')[1].split())))
Z=[];e=[];rt=[]
for f in glob.glob('tc.*.dump'):
    for l in open(f):
        p=l.split()
        if len(p)==20 and p[0]!='E' and abs(int(p[4]))<2500: Z.append(list(map(float,p[6:19])));e.append(abs(int(p[4])-int(p[5])));rt.append(int(p[1]))
Z=np.array(Z);e=np.array(e,float);f=np.clip(Z@w,0,6.5);ln=lambda x:np.log(np.minimum(x,600)+.5);rk=lambda x:np.argsort(np.argsort(x+1e-6*rng.random(len(x))))
y=ln(e);c=lambda a,b:(np.corrcoef(a,b)[0,1],np.corrcoef(rk(a),rk(b))[0,1])
print('leaves',len(e),'var ln|e| %.2f'%y.var(),'forecast vs truth: log corr %.2f rank %.2f'%c(f,y),'var of forecast %.2f'%f.var())
for nm,draw,k in (('Gaussian',lambda n:np.abs(rng.normal(size=n)),1.0),('Laplace',lambda n:rng.exponential(size=n),0.8),('uniform',lambda n:rng.random(n),1.6)):
    # widen the spread of sizes until ln|e| varies as much as observed: that world has the most forecastable sizes
    best=None
    for s in np.linspace(0,3,121):
        sg=(f-f.mean())/f.std()*s+f.mean()+math.log(k); v=ln(np.exp(sg)*draw(len(f))).var()
        if v<=y.var(): best=s
    if best is None: print(nm,'varies more than observed even with one size for all: limit 0');continue
    sg=(f-f.mean())/f.std()*best+f.mean()+math.log(k); x=ln(np.exp(sg)*draw(len(f)))
    print(nm,'errors, true spread known: log corr %.2f rank %.2f'%c(sg,x),'(sd of ln size %.2f)'%best)
