import sys,json,random,threading,queue,subprocess,chess,chess.syzygy,zlib
from first import longest
ENG='~/fortress1228/rd'; TB='~/syzygy'
class E:
    def __init__(s,sm=None):
        s.p=subprocess.Popen([ENG],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
        s.w('uci');s.r('uciok');s.w('setoption name Hash value 32');s.w('setoption name OwnBook value false');s.w('setoption name SyzygyPath value '+TB);s.w('isready');s.r('readyok')
        s.tb=chess.syzygy.open_tablebase(TB)
    def w(s,l): s.p.stdin.write(l+'\n')
    def r(s,k):
        o=[]
        while 1:
            l=s.p.stdout.readline()
            if not l: raise RuntimeError('engine died')
            o.append(l)
            if l.startswith(k): return o
    def go(s,fen,mv,n,sm=None):
        s.w('position fen '+fen+(' moves '+' '.join(mv) if mv else ''));s.w(f'go nodes {n}'+(' searchmoves '+' '.join(sm) if sm else ''))
        o=s.r('bestmove');v=None
        for l in o:
            t=l.split()
            if 'score' in t and l.startswith('info'):
                i=t.index('score');x=int(t[i+2]);v=x if t[i+1]=='cp' else (10000 if x>0 else -10000)
        return o[-1].split()[1],v
    def new(s): s.w('ucinewgame');s.w('isready');s.r('readyok')
def playout(e,fen,seed,strong,nodes=10000,res=600):
    """strong: colour whose phantom score we track. returns (white result, longest strong run >=100cp)"""
    rnd=random.Random(seed);b=chess.Board(fen);e.new();mv=[];lo=hi=0;run=best=0;sgn=0
    for ply in range(400):
        if chess.popcount(b.occupied)<=5 and not b.castling_rights:
            w=e.tb.probe_wdl(b);r=.5 if abs(w)<2 else (1. if (w>0)==b.turn else 0.); return r,best
        o=b.outcome(claim_draw=True)
        if o: return (.5 if o.winner is None else float(o.winner)),best
        m,v=e.go(fen,mv,int(nodes*rnd.uniform(.5,1.5)))
        if v is not None:
            if b.turn==strong:
                run=run+1 if v>=100 else 0;best=max(best,run)
            wv=v if b.turn else -v
            lo=lo+1 if abs(v)<=10 else 0
            sg=(wv>=res)-(wv<=-res); hi=hi+1 if sg and sg==sgn else (1 if sg else 0); sgn=sg
            if ply>=40 and lo>=16: return .5,best
            if hi>=6: return (1. if sgn>0 else 0.),best
        b.push_uci(m);mv.append(m)
    return .5,best
def after(fen,m):
    b=chess.Board(fen);b.push_uci(m);return b.fen()
def many(e,fen,n,tag,us,strong,nodes=10000,res=600):
    o=[playout(e,fen,zlib.crc32(f'{tag}{i}'.encode()),strong,nodes,res) for i in range(n)]
    return [(r if us else 1-r,k) for r,k in o]
def alts(e,p,k=2,need=0):
    b=chess.Board(p[0]);left=[m.uci() for m in b.legal_moves if m.uci()!=p[1]];out=[]
    for _ in range(k):
        if not left: break
        e.new();m,v=e.go(p[0],[],300000,left)
        if v is None or (need is not None and v<=need): break
        out.append((m,v));left.remove(m)
    return out
def strong(e,g):
    n,st=longest(g,1,1.0);own=[i for i,p in enumerate(g['pl']) if p[3]]
    j=own.index(st);mid=own[j+9];us=chess.Board(g['pl'][mid][0]).turn;out=dict(id=g['id'],opp=g['opp'],kind='strong',won=g['r']==1,run=n,mid=after(*g['pl'][mid][:2]))
    a=many(e,out['mid'],8,g['id']+'A',us,us);out['A']=a
    if sum(r==.5 for r,_ in a)<7: return out
    idx=[own[max(0,min(len(own)-1,j-10+round(q*19/5)))] for q in range(6)];c=[]
    for t in sorted(set(idx)):
        p=g['pl'][t]
        if p[2] is None: continue
        for m,v in alts(e,p): 
            s=many(e,after(p[0],m),4,g['id']+f'B{t}{m}',us,us);c.append((sum(r for r,_ in s)/4,v,t,m))
    if c:
        out['c']=c;x=max(c);out['pick']=x
        out['fresh']=many(e,after(g['pl'][x[2]][0],x[3]),16,g['id']+'F',us,us)
    return out
def adj(e,g):
    us=chess.Board(g['pl'][0][0]).turn==bool(g['pl'][0][3]);return dict(id=g['id'],opp=g['opp'],kind='adj',end=g['end'],a=many(e,g['end'],2,g['id']+'E',us,us,10000,99999))
def weak(e,g):
    own=[i for i,p in enumerate(g['pl']) if p[3] and p[2] is not None and -3<=p[2]<=-.5 and p[4]>5];out=dict(id=g['id'],opp=g['opp'],kind='weak')
    if len(own)<6: return out
    us=chess.Board(g['pl'][own[0]][0]).turn;c=[];f=lambda s:sum(r==.5 and k>=20 for r,k in s)
    for q in range(6):
        t=own[round(q*(len(own)-1)/5)];p=g['pl'][t]
        for m,v in alts(e,p,2,None):
            s=many(e,after(p[0],m),4,g['id']+f'B{t}{m}',us,not us);c.append((f(s),sum(r for r,_ in s)/4,v,t,m))
    x=max(c);out['c']=c;out['pick']=x;p=g['pl'][x[3]]
    out['fresh']=many(e,after(p[0],x[4]),16,g['id']+'F',us,not us);out['base']=many(e,after(*p[:2]),16,g['id']+'G',us,not us)
    return out
if __name__=='__main__':
    mode=sys.argv[1]
    if mode=='control':
        e=E()
        for nm,f in(('locked+R','8/8/4k3/1p1p1p1p/pPpPpPpP/P1P1P1P1/3RK3/8 w - - 0 1'),('Penrose','8/p7/kpP5/qrp1b3/rpP2b2/pP4b1/P3K3/8 w - - 0 1'),('planted lock h4','8/8/4k3/1p1p1p1p/pPpPpPpP/P1P1P1P1/3RK3/8 b - - 0 1'),('planted open hxg4','8/8/4k3/1p1p1p1p/pPpPpPP1/P1P1P1P1/3RK3/8 b - - 0 1')):
            print(nm,e.go(f,[],300000),many(e,f,8,nm,True,nm!='Penrose',10000,99999),flush=True)
        g=chess.Board('8/8/4k3/1p1p1p1p/pPpPpPp1/P1P1P1PP/3RK3/8 w - - 0 1');print('planted choice',e.go(g.fen(),[],1000000));sys.exit()
    G=[json.loads(l) for l in open('games.jsonl')];R=random.Random(1228)
    S=[g for g in G if g['r']<1 and longest(g,1,1.0)[0]>=20];W=[g for g in G if g['r']==1 and longest(g,1,1.0)[0]>=20];L=[g for g in G if g['r']==0]
    for x in(S,W,L): R.shuffle(x)
    A=[g for g in G if g['r']==1 and g['term']=='adjudication' and g['pl'][-1][4]>5];R.shuffle(A)
    J=[('s',g) for g in S]+[('s',g) for g in W[:40]];J+=[('a',g) for g in A[:120]];R.shuffle(J);J+=[('w',g) for g in L];del G
    done={json.loads(l)['id'] for l in open('out.jsonl')} if __import__('os').path.exists('out.jsonl') else set();q=queue.Queue();[q.put(j) for j in J if j[1]['id'] not in done];out=open('out.jsonl','a');lk=threading.Lock()
    def work():
        e=E()
        while 1:
            try:k,g=q.get_nowait()
            except queue.Empty:return
            try:o=(adj if k=='a' else strong if k=='s' else weak)(e,g)
            except Exception as x:o=dict(id=g['id'],err=repr(x));e=E()
            with lk:out.write(json.dumps(o)+'\n');out.flush()
    T=[threading.Thread(target=work) for _ in range(4)];[t.start() for t in T];[t.join() for t in T]
