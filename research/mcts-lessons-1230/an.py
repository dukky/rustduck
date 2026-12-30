# an.py DATA: tests B and C of docs/mcts-lessons-2026-12-30.md. DATA holds pos.txt, out/ (moves "i move score ..."), jud/ (values "i move cp"), new/ (this study's out and jud)
import sys,glob,math,random,collections
D=sys.argv[1]+'/'; N=4250; R=random.Random(1230)
pos=[l.rstrip('\n').split(';') for l in open(D+'pos.txt')][:N]; line=[p[0] for p in pos]
def rd(pat):
    d={}
    for f in glob.glob(pat):
        for l in open(f):
            x=l.split(); d[int(x[0])]=(x[1],None if x[2]=='None' else int(x[2]))
    return d
J={'A':{},'S':{}}
for n,k in (('A','A'),('S3','S')):
    for f in glob.glob(D+f'jud/{n}.*'):
        for l in open(f):
            i,m,v,*_=l.split()
            if v!='nan': J[k][(int(i),m)]=float(v)
for k in 'AS':
    for f in glob.glob(D+f'new/jud/{k}.*'):
        for l in open(f):
            i,m,v=l.split()
            if v!='nan': J[k][(int(i),m)]=float(v)
base=rd(D+'out/main.*'); arms={n:rd(D+f'out/{n}.*') for n in {f.split('/')[-1].rsplit('.',1)[0] for f in glob.glob(D+'out/*')}}
arms['MCTS']=rd(D+'new/out/m100000.*')
# S on A's scale: slope that makes S regress on A with 1 (as the earlier study)
def pr(v,k): return 1/(1+math.exp(-max(-5000,min(5000,v))/k))
both=[(J['A'][x],J['S'][x]) for x in J['A'] if x in J['S']]
def slope(k):
    a=[pr(x,300) for x,_ in both]; s=[pr(y,k) for _,y in both]; ma=sum(a)/len(a); ms=sum(s)/len(s)
    return sum((x-ma)*(y-ms) for x,y in zip(a,s))/sum((x-ma)**2 for x in a)
lo,hi=50,1500
for _ in range(30):
    mid=(lo+hi)/2
    if slope(mid)>1: lo=mid
    else: hi=mid
KS=(lo+hi)/2; print('scale of S',round(KS))
def val(k,i,m): v=J[k].get((i,m)); return None if v is None else 100*pr(v,300 if k=='A' else KS)
L=sorted(set(line)); byl=collections.defaultdict(list)
for i,l in enumerate(line): byl[l].append(i)
def ci(f,idx=None,B=1000):
    # f: dict i -> value; mean over N positions given; bootstrap by opening line
    ls=[(sum(f[i] for i in byl[l] if i in f),sum(1 for i in byl[l] if i in f)) for l in L]; ls=[x for x in ls if x[1]]
    n=sum(x[1] for x in ls)
    if not n: return (0,0,0,0)
    m=sum(x[0] for x in ls)/n; b=[]
    for _ in range(B):
        t=R.choices(ls,k=len(ls)); b.append(sum(x[0] for x in t)/max(1,sum(x[1] for x in t)))
    b.sort(); return (m,b[int(.025*B)],b[int(.975*B)],n)
def diffs(a):
    dS,dA,ch={}, {}, {}
    for i in range(N):
        if i not in base or i not in arms[a]: continue
        m0,m1=base[i][0],arms[a][i][0]
        if m0==m1: dS[i]=dA[i]=ch[i]=0.; continue
        v=[val(k,i,m) for k in 'AS' for m in (m0,m1)]
        if None in v: continue
        dA[i]=v[1]-v[0]; dS[i]=v[3]-v[2]; ch[i]=((dS[i] if dA[i]>0 else 0)+(dA[i] if dS[i]>0 else 0))/2
    return dA,dS,ch
f3=lambda t:f'{t[0]:+.3f} [{t[1]:+.3f}, {t[2]:+.3f}]'
print('B. against main at 100k: hundredths of a point a move'); Dm=diffs('MCTS'); res=[]
for a in arms:
    if a=='main': continue
    dA,dS,ch=diffs(a); 
    if len(ch)<3000: continue
    res.append((ci(dS)[0],a,sum(1 for i in ch if arms[a][i][0]!=base[i][0])/len(ch),ci(dA),ci(dS),ci(ch),ci({i:Dm[2][i]-ch[i] for i in ch if i in Dm[2]}) if a!='MCTS' else None))
for r in sorted(res,reverse=True):
    if r[1] in('MCTS','prev','c93','c93-50k','c93-150k','c93-200k','c93-n1','c93-n2','n-as1','c93-lmr','g18','c93-hist','n-rel512c','c93-rfp'): print(f'{r[1]:10s} other move {r[2]:.0%}  A {f3(r[3])}  S {f3(r[4])}  chooser {f3(r[5])}  MCTS chooser less this {f3(r[6]) if r[6] else ""}')
print('chooser gain over all',len(res),'arms: rank of MCTS',1+sum(1 for r in res if r[5][0]>[x for x in res if x[1]=='MCTS'][0][5][0]))
# classes
sys.path.insert(0,D+'../py')
import chess
PV={1:100,2:320,3:330,4:500,5:950,6:20000}
def see(b,m):
    # plain swap-off by playing recaptures with the least valuable piece
    def gain(b,sq):
        best=0; c=[x for x in b.generate_legal_captures(to_mask=chess.BB_SQUARES[sq])]
        if not c: return 0
        x=min(c,key=lambda x:PV[b.piece_type_at(x.from_square)]); v=PV[b.piece_type_at(sq)]; b.push(x); g=v-gain(b,sq); b.pop(); return max(0,g)
    v=PV[b.piece_type_at(m.to_square)] if b.piece_type_at(m.to_square) else (100 if b.is_en_passant(m) else 0)
    b.push(m); g=v-gain(b,m.to_square); b.pop(); return g
cl=collections.defaultdict(set)
for i in range(N):
    if i not in base or i not in arms['MCTS']: continue
    t=pos[i][4].split(' moves '); b=chess.Board(t[0])
    for u in (t[1].split() if len(t)>1 else []): b.push_uci(u)
    n=sum(1 for p in b.piece_map().values() if p.piece_type not in(1,6))
    cl['pieces 9+' if n>=9 else 'pieces 5-8' if n>=5 else 'pieces 0-4'].add(i)
    cl['level (within 100)' if abs(base[i][1] or 0)<=100 else 'not level'].add(i)
    if b.is_check(): cl['in check'].add(i)
    m0=chess.Move.from_uci(base[i][0]); m1=chess.Move.from_uci(arms['MCTS'][i][0])
    cl['main: capture' if b.is_capture(m0) else 'main: no capture'].add(i)
    if m0!=m1: cl['MCTS: check' if b.gives_check(m1) else 'MCTS: capture' if b.is_capture(m1) else 'MCTS: quiet, loses material' if see(b,m1)<0 else 'MCTS: other quiet'].add(i)
    w,k=b.pieces(1,True),b.pieces(1,False); bl=sum(1 for s in w if s+8 in k)*2
    if bl>=6: cl['6+ blocked pawns'].add(i)
    kf=[chess.square_file(b.king(c)) for c in(True,False)]
    if b.pieces(5,True) and b.pieces(5,False) and (kf[0]<4)!=(kf[1]<4): cl['kings on opposite wings'].add(i)
    if not b.is_check() and not b.is_capture(m0) and not m0.promotion: cl['_label'].add(i)
half={l:k%2 for k,l in enumerate(R.sample(L,len(L)))}
print('classes: MCTS less main, S; half 1 | half 2 | all; share where moves differ; chooser')
for c in sorted(cl):
    if c[0]=='_': continue
    h=[ci({i:Dm[1][i] for i in cl[c] if i in Dm[1] and half[line[i]]==q}) for q in(0,1)]; al=ci({i:Dm[1][i] for i in cl[c] if i in Dm[1]}); ca=ci({i:Dm[0][i] for i in cl[c] if i in Dm[0]})
    print(f'{c:28s} n {al[3]:5d}  {f3(h[0])} | {f3(h[1])} | S {f3(al)} A {f3(ca)} chooser {f3(ci({i:Dm[2][i] for i in cl[c] if i in Dm[2]}))}')
# C
lab={'main 5k':rd(D+'new/out/r5000.*'),'main 10k':rd(D+'new/out/r10000.*'),'tree at 5k time':rd(D+'new/out/m5000.*'),'tree at 10k time':rd(D+'new/out/m10000.*'),'tree at 100k time':rd(D+'new/out/m100000.*'),'main 100k':base}
idx=[i for i in cl['_label'] if all(i in lab[a] and lab[a][i][1] is not None and abs(lab[a][i][1])<20000 for a in lab) and all((i,base[i][0]) in J[k] for k in 'AS')]
print('C. positions',len(idx))
for k in 'AS':
    T={i:pr(J[k][(i,base[i][0])],300 if k=='A' else KS) for i in idx}; E={}; P={}
    def fit(I,x):
        g=[40*1.03**q for q in range(130)]; return min(g,key=lambda s:sum((pr(x[i],s)-T[i])**2 for i in I))
    H=[[i for i in idx if half[line[i]]==q] for q in(0,1)]
    for a in lab:
        x={i:lab[a][i][1] for i in idx}; P[a]={}
        for q in(0,1):
            s=fit(H[1-q],x)
            for i in H[q]: P[a][i]=pr(x[i],s)
    for w in(.25,.5,.75): P[f'{1-w:.2f} main 5k + {w:.2f} tree 5k']={i:(1-w)*P['main 5k'][i]+w*P['tree at 5k time'][i] for i in idx}
    P['mean main 5k + main 10k']={i:(P['main 5k'][i]+P['main 10k'][i])/2 for i in idx}
    for a in P: E[a]={i:(P[a][i]-T[i])**2 for i in idx}
    print(' truth',k)
    for a in P:
        ref='main 5k' if a in('tree at 5k time','main 10k') else 'main 10k'
        ls=[(sum(E[a][i] for i in byl[l] if i in E[a]),sum(E[ref][i] for i in byl[l] if i in E[a])) for l in L]; bs=[]
        for _ in range(1000):
            t=R.choices(ls,k=len(ls)); bs.append(sum(x[0] for x in t)/sum(x[1] for x in t)-1)
        bs.sort(); m=sum(x[0] for x in ls)/sum(x[1] for x in ls)-1
        print(f'  {a:34s} rmse {math.sqrt(sum(E[a].values())/len(idx)):.4f}  squared error against {ref}: {m:+.1%} [{bs[25]:+.1%}, {bs[975]:+.1%}]')
# E
st={int(l.split()[0]):list(map(float,l.split()[1:])) for l in open((sys.argv[2] if len(sys.argv)>2 else D+'new/static.txt'))}
at=lambda v:math.atanh(max(-.9975,min(.9975,v)))*297
def mx(i,w,k): return at((1-w)*math.tanh(st[i][0]/297)+w*st[i][k])
C={'threat net':lambda i:at(math.tanh(st[i][0]/297)),'net before':lambda i:at(st[i][2]),'both, 0.35':lambda i:mx(i,.35,2),'both, 0.50':lambda i:mx(i,.5,2),'correction 0.10':lambda i:mx(i,.1,1),'correction 0.35':lambda i:mx(i,.35,1),'correction alone':lambda i:at(st[i][1])}
jdx=[i for i in cl['_label'] if all((i,base[i][0]) in J[k] for k in 'AS')]; print('E. positions',len(jdx))
for k in 'SA':
    T={i:pr(J[k][(i,base[i][0])],300 if k=='A' else KS) for i in jdx}; E={}
    H=[[i for i in jdx if half[line[i]]==q] for q in(0,1)]
    for a,f in C.items():
        x={i:f(i) for i in jdx}; E[a]={}
        for q in(0,1):
            s=min([40*1.03**z for z in range(130)],key=lambda s:sum((pr(x[i],s)-T[i])**2 for i in H[1-q]))
            for i in H[q]: E[a][i]=(pr(x[i],s)-T[i])**2
    print(' truth',k)
    for a in C:
        ls=[(sum(E[a][i] for i in byl[l] if i in E[a]),sum(E['threat net'][i] for i in byl[l] if i in E[a])) for l in L]; bs=[]
        for _ in range(1000):
            t=R.choices(ls,k=len(ls)); bs.append(sum(x[0] for x in t)/sum(x[1] for x in t)-1)
        bs.sort(); print(f'  {a:18s} squared error against the threat net {sum(x[0] for x in ls)/sum(x[1] for x in ls)-1:+.1%} [{bs[25]:+.1%}, {bs[975]:+.1%}]')
