# gp.py out slot base_opts mode(evolve|random) seed seconds nodes [seed programs file]
# Asynchronous halving on positions 0-150-600-2400; loss a move in expected score.
import random,sys,time,math,os
from uci import E
NODE="e d imp delta corr cut ttm ttpv ttd pc th ply".split()
MOVE="e d imp delta m hist cont cut pv ttpv ttm chk kil pc r qt".split()
BIN=['+','-','*','/','min','max','>']; ST=[150,600,2400]
def load(lo,hi):
    r=[]
    for l in open('pos.txt'):
        k,p,v=l.rstrip().split('|'); V={a.split(':')[0]:float(a.split(':')[1]) for a in v.split()}; r.append((int(k),p,V))
    r.sort(); return r[lo:hi]
def base(s): return {k:v for k,v in (x.split('=') for x in s.split(';') if x)}
def ev(e,opt,T,n):
    e.set(opt); L=[];M=[]
    for _,p,V in T:
        m,_c=e.go(p,n); L.append(max(V.values())-V[m]); M.append(m)
    return L,M
def const(r): return int(round(2**r.uniform(0,9)))*(1 if r.random()<.75 else -1) if r.random()<.93 else 0
def tree(r,I,d):
    if d==0 or r.random()<.15: return r.choice(I) if r.random()<.65 else const(r)
    x=r.random()
    if x<.06: return ('if',tree(r,I,d-1),tree(r,I,d-1),tree(r,I,d-1))
    if x<.10: return (r.choice(['neg','abs']),tree(r,I,d-1))
    return (r.choice(BIN),tree(r,I,d-1),tree(r,I,d-1))
def rpn(t): return ','.join(rpn(x) for x in t[1:])+','+t[0] if isinstance(t,tuple) else str(t)
def size(t): return 1+sum(map(size,t[1:])) if isinstance(t,tuple) else 1
def paths(t,p=()):
    yield p
    if isinstance(t,tuple):
        for i,x in enumerate(t[1:],1): yield from paths(x,p+(i,))
def at(t,p):
    for i in p: t=t[i]
    return t
def put(t,p,n): return n if not p else t[:p[0]]+(put(t[p[0]],p[1:],n),)+t[p[0]+1:]
def mutate(r,I,t):
    p=r.choice(list(paths(t))); s=at(t,p); x=r.random()
    c=[q for q in paths(t) if isinstance(at(t,q),int)]
    if x<.4 and c:
        p=r.choice(c); v=at(t,p); return put(t,p,int(round(v*2**r.uniform(-1,1))) if r.random()<.8 and v else v+r.choice([-1,1]))
    if x<.55 and isinstance(s,tuple) and s[0] in BIN: return put(t,p,(r.choice(BIN),)+s[1:])
    if x<.65 and isinstance(s,tuple): return put(t,p,r.choice(s[1:]))
    if x<.8: return put(t,p,(r.choice(BIN),s,tree(r,I,1)))
    return put(t,p,tree(r,I,2))
def parse(s):
    st=[]
    for w in s.split(','):
        k=3 if w=='if' else 1 if w in('neg','abs') else 2 if w in BIN else 0
        if k: a=st[-k:]; del st[-k:]; st.append((w,*a))
        else: st.append(int(w) if w.lstrip('-').isdigit() else w)
    return st[0]
if __name__=='__main__':
    out,slot,b,mode,seed,secs,n=sys.argv[1:8]; r=random.Random(int(seed)); n=int(n); I=NODE if slot=='RuleNode' else MOVE
    T=load(0,2400); e=E(); B=base(b); t0=time.time(); o=open(out,'w')
    seeds=[parse(l.split()[0]) for l in open(sys.argv[8])] if len(sys.argv)==9 else []
    pop=[]; seen={}; sig={}; rung=[[],[],[]]; cost=0; q=list(seeds)
    key=lambda i:(-i['s'],i['f']+2e-6*size(i['t']))
    def pick():
        c=r.sample(pop,min(5,len(pop))); return min(c,key=key)['t']
    while time.time()-t0<float(secs):
        if q: t=q.pop()
        elif mode=='random' or len(pop)<60: t=tree(r,I,r.choice([1,2,3,3]))
        else:
            t=pick()
            if r.random()<.3:
                u=pick(); t=put(t,r.choice(list(paths(t))),at(u,r.choice(list(paths(u)))))
            else:
                t=mutate(r,I,t)
                if r.random()<.3: t=mutate(r,I,t)
        s=rpn(t)
        if size(t)>25 or s in seen: continue
        if not isinstance(t,tuple): continue
        seen[s]=1
        if mode=='shuffle':
            if not pop: fake=[(int(l.split()[0]),float(l.split()[1])/100) for f in sys.argv[8].split(':') for l in open(f)]; lim=int(sys.argv[9])
            h,f=r.choice(fake); g=ST.index(h); pop.append({'t':t,'s':g,'f':f})
            if len(pop)>60: pop.sort(key=key); pop=pop[:45]+r.sample(pop[45:],min(14,len(pop)-45))
            o.write(f'{h} {100*f:.4f} {s} 0 {len(seen)} 0\n')
            if len(seen)>=lim: break
            continue
        L=[]; M=[]; s2='dup'
        for g,hi in enumerate(ST):
            a,m=ev(e,{**B,slot:s},T[len(L):hi],n); L+=a; M+=m; cost+=len(a); f=sum(L)/len(L)
            if g==0:
                k=tuple(M); dup=k in sig
                if dup: break
                sig[k]=s
            rung[g].append(f); z=sorted(rung[g])
            if f>z[min(len(z)-1,len(z)//3)] and len(z)>3: break
        if dup: continue
        ind={'t':t,'s':g,'f':f}; pop.append(ind)
        if len(pop)>60 and mode!='random':
            pop.sort(key=key); pop=pop[:45]+r.sample(pop[45:],min(14,len(pop)-45))
        o.write(f'{len(L)} {100*f:.4f} {s} {cost} {len(seen)} {time.time()-t0:.0f}\n'); o.flush()
