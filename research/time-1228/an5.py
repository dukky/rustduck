import sys,glob
S2_=open('an2.py').read();i=S2_.index("# 1. what each doubling");j=S2_.index("# 2. one clock");k_=S2_.index("r=sim(hstop(price0/50))");pre=S2_[:i];code=S2_[j:k_]
exec(pre);exec(code)
n_=np.array([r['n'] for r in R])
X=float(sys.argv[1]) if len(sys.argv)>1 else 0
def lin(x,a,b): return lambda p,i,s,h:tstop(p,i,min(h,s*x*(a+b*min(60,R[i]['n']))/100),h)
def run(n,a,b,x=0):
    lo,hi=.3,3
    if x: m=x;r=sim(lin(x,a,b))
    else:
        for _ in range(13):
            m=math.sqrt(lo*hi);r=sim(lin(m,a,b))
            if r[0].mean()>B0: hi=m
            else: lo=m
    show(n+' x%.3f left %.0f'%(m,r[3]),r);show('    same, no credit for nodes',r,1,False);return r
r=run('FROZEN late tilt',60,1.6,X);print('time share of turns',[(a,int(T[0][(n_>=a)&(n_<b)].mean()),int(r[0][(n_>=a)&(n_<b)].mean())) for a,b in((0,10),(10,20),(20,35),(35,55),(55,300))])
run('REVERSED tilt',140,-1.3);run('half tilt',80,.8);run('stronger',45,2.4)
print('done5')
