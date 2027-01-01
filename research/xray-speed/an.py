import sys,array,collections
a=array.array('I'); b=open(sys.argv[1],'rb').read(); a.frombytes(b[:len(b)//4*4]); n=len(a); i=0
K='PNBRQK'
C=collections.Counter(); hist=collections.Counter(); use=collections.Counter(); cls=collections.Counter(); seq=[]
def dec(r):
    b=r%64; r//=64; t=r%12; r//=12; x=r%12; s=r//12; return s,x,t,b
def slides(s): return (s//3, s%3+2)
def klass(r):
    s,x,t,b=dec(r); sc,sk=slides(s); xc,xk=divmod(x,6); tc,tk=divmod(t,6)
    V=[1,3,3,5,9,99]
    if xc==sc and tc==sc: return 'own-own' 
    if xc==sc: return 'own-enemy (discovered)'
    if tc==sc: return 'enemy-own (defence)'
    return 'enemy-enemy K' if tk==5 else 'enemy-enemy worth more' if V[tk]>V[xk] else 'enemy-enemy rest'
while i+7<n:
    assert a[i]==0xFFFFFFF0; at,sl,look,att,g,m=a[i+1:i+7]; i+=7
    if i+2*m>n: break
    C['updates']+=1; C['squares']+=at; C['sliders']+=sl; C['looked']+=look; C['seen by attack sets']+=att; C['gone']+=g; C['came']+=m-g; C['empty']+=m==0; C['nolook']+=look==0; hist[m]+=1
    for p in range(2):
        G=list(a[i:i+g]); N=list(a[i+g:i+m]); i+=m
        d=sum((collections.Counter(G)&collections.Counter(N)).values()); C['dup pairs, both sides']+=d
        for L in (G,N):
            c=collections.Counter(L)
            for r in L:
                s,x,t,b=dec(r); sc,sk=slides(s); tc,tk=divmod(t,6)
                if 2<=tk<=4:
                    q=((tc*3+tk-2)*12+x)*12+sc*6+sk; q=q*64+b
                    if c[q]: C['with mirror image']+=1
                cls[klass(r)]+=1
        for r in N: use[r]+=1
        seq+=N
u=C['updates']
for k,v in C.items(): print(f'{k:28s} {v/u:.3f}')
c=0
print('rows a side cumulative',[(k,round(sum(v for j,v in hist.items() if j<=k)/u,3)) for k in (0,1,2,3,4,6,8,12,16,24)])
t=sum(cls.values())
for k,v in cls.most_common(): print(f'{k:28s} {v/t:.3f}')
T=len(seq); s=0
for j,(r,k) in enumerate(use.most_common()):
    s+=k
    if j+1 in (64,256,1024,4096,8192): print('added rows: top',j+1,round(s/T,3))
print('distinct',len(use),'of',T)
