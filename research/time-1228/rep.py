# collect.py worker nworkers : traces of own turns of real timed games, with independent verdicts per held move
import sys,glob,random,subprocess,json,chess,chess.pgn,re,os
w,nw=int(sys.argv[1]),int(sys.argv[2]); K=300 # nodes per ms at 10+0.1
P=os.path.expanduser('~/obworker/src/Client/PGNs/')
games=[]
for t in ('187','188','195','196','200','206'):
    for f in sorted(glob.glob(P+t+'.*.pgn')):
        fh=open(f)
        while True:
            g=chess.pgn.read_game(fh)
            if g is None: break
            if g.headers.get('Result') in ('1-0','0-1','1/2-1/2'): games.append((os.path.basename(f),g))
# one game per opening position
seen=set();G=[]
random.Random(7).shuffle(games)
for f,g in games:
    k=' '.join(g.headers['FEN'].split()[:4])
    if k in seen: continue
    seen.add(k);G.append(g)
print('games',len(games),'openings',len(G),file=sys.stderr,flush=True)
E=subprocess.Popen(['./tr'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
def send(s): E.stdin.write(s+'\n');E.stdin.flush()
def go(pos,n):
    send(pos);send('go nodes %d'%n);it=[];T=None
    while True:
        l=E.stdout.readline().split()
        if not l: raise SystemExit('engine died')
        if l[:3]==['info','string','T']: it[-1]+= [int(x) for x in l[3:]]
        elif l[0]=='info' and l[1]=='depth':
            c=int(l[5]); c=c if l[4]=='cp' else (30000-abs(c) if c>0 else -30000+abs(c))
            it.append([int(l[2]),c,int(l[7]),l[11]])
        elif l[0]=='bestmove': return it,l[1]
def new(h=64,tr=0):
    send('setoption name Hash value %d'%h);send('setoption name TmTrace value %d'%tr);send('ucinewgame');send('isready')
    while E.stdout.readline().strip()!='readyok': pass
D={}
for f in glob.glob('tr.*.jsonl'):
    for l in open(f):
        if l.endswith('}\n'):
            q=json.loads(l)
            if q['J']: D[q['g'],q['n']]=q['J']
out=open('rep.%d.jsonl'%w,'a')
for gi,g in enumerate(G):
    if gi%nw!=w: continue
    r=random.Random(gi); side=r.random()<.5; off=r.randrange(5)
    fen=g.headers['FEN']; b=g.board(); ms=[]; n=0; base,inc=[float(x) for x in g.headers['TimeControl'].split('+')]; clk=base; nodes=list(g.mainline())
    res={'1-0':1,'0-1':0}.get(g.headers['Result'],.5); res=res if side else 1-res
    for x in nodes:
        stm=b.turn==side
        if stm:
            m=re.search(r'/\d+ ([\d.]+)s',x.comment); t=float(m.group(1)) if m else 0; sc=re.match(r'([+-][\d.]+)/',x.comment)
            if (gi,n) in D:
                pos='position fen '+fen+' moves '
                new(24,1)
                it,_=go(pos+' '.join(ms) if ms else 'position fen '+fen,800000)
                cand=[]
                for i in it:
                    if i[2]>=2000 and i[3] not in cand: cand.append(i[3])
                J=dict(D[gi,n]);cand=[c for c in cand if c not in J]
                if cand:
                    for c in cand:
                        bb=b.copy();bb.push_uci(c)
                        if bb.is_checkmate(): J[c]=[30000,30000];continue
                        if bb.is_stalemate() or bb.is_insufficient_material() or bb.is_repetition(3) or bb.halfmove_clock>=100: J[c]=[0,0];continue
                        v=[]
                        for h,nn in ((64,1000000),(24,400000)):
                            new(h,0); q,_=go(pos+' '.join(ms+[c]),nn); v.append(-q[-1][1])
                        J[c]=v
                out.write(json.dumps(dict(g=gi,n=n,clk=clk/base,inc=inc/base,t=t/base,res=res,sc=float(sc.group(1)) if sc else None,pc=len(b.piece_map()),it=it,J=J))+'\n');out.flush()
            n+=1; clk+=inc-t
        ms.append(x.move.uci());b.push(x.move)
