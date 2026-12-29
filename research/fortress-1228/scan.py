import sys,re,json,chess,chess.pgn,io,multiprocessing as mp
def games(f):
    b=[]
    for l in open(f,errors='replace'):
        if l.startswith('[Event ') and b: yield ''.join(b); b=[]
        b.append(l)
    if b: yield ''.join(b)
R=re.compile(r'([+-]?(?:\d+\.\d+|M\d+))/(\d+)')
def sc(c):
    m=R.search(c)
    if not m: return None
    s=m[1]
    if 'M' in s: return -100.0 if s[0]=='-' else 100.0
    return float(s)
def one(a):
    f,i,t=a
    g=chess.pgn.read_game(io.StringIO(t)); h=g.headers
    if 'rustduck' not in (h['White'],h['Black']): return None
    us=h['White']=='rustduck'
    r={'1-0':1,'0-1':0,'1/2-1/2':.5}.get(h['Result'])
    if r is None: return None
    if not us: r=1-r
    b=g.board(); pl=[]
    for n in g.mainline():
        turn=b.turn==chess.WHITE
        pl.append((b.fen(),n.move.uci(),sc(" ".join(n.comments)),int(turn==us),chess.popcount(b.occupied),b.halfmove_clock))
        b.push(n.move)
    return dict(id=f"{f.split('/')[-2]}:{i}",opp=h['Black'] if us else h['White'],r=r,term=h.get('Termination'),op=pl and next((p[0] for p in pl if p[2] is not None),''),end=b.fen(),outcome=str(b.outcome(claim_draw=True).termination) if b.outcome(claim_draw=True) else '',pl=pl)
if __name__=='__main__':
    out=open(sys.argv[1],'w'); n=0
    def gen():
        for f in sys.argv[2:]:
            for i,t in enumerate(games(f)): yield f,i,t
    with mp.Pool(4) as p:
        for x in p.imap(one,gen(),20):
            if x: out.write(json.dumps(x)+'\n'); n+=1
    print(n)
