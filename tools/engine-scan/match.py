"""Fixed-node match between two settings of one binary. usage: match.py OUT NODES HASH PAIRS ENVA ENVB [EXEA EXEB] (ENV as K=V,K=V or -)"""
import sys,os,json,math,random,chess,subprocess; sys.path.insert(0,'.'); import uci
out,nodes,h,pairs=sys.argv[1],int(sys.argv[2]),int(sys.argv[3]),int(sys.argv[4]); envs=sys.argv[5:7]; exes=sys.argv[7:9] or ['./scan4','./scan4']
def mk(k):
    old=dict(os.environ)
    if envs[k]!='-': os.environ.update(dict(x.split('=') for x in envs[k].split(',')))
    e=uci.E(exes[k],{'Hash':h}); os.environ.clear(); os.environ.update(old); return e
E=[mk(0),mk(1)]
G=json.load(open('games60.json')); fens=sorted({g['fen'] for g in G}); random.Random(7).shuffle(fens)
pr=[]
for n in range(pairs):
    f=fens[n%len(fens)]; tot=0
    for a in (0,1):
        for e in E: e.new()
        b=chess.Board(f); mv=[]; win=dr=0; res=None
        while res is None:
            if b.is_checkmate(): res=0 if b.turn==chess.WHITE else 1; break
            if b.is_stalemate() or b.is_insufficient_material() or b.halfmove_clock>=100 or b.is_repetition(3) or len(mv)>300: res=.5; break
            k=a if b.turn==chess.WHITE else 1-a
            m,i=E[k].go(f'position fen {f}'+(' moves '+' '.join(mv) if mv else ''),f'nodes {nodes}'); s=i[-1]['score'] if i else 0
            w=s if b.turn==chess.WHITE else -s
            win=(win+1 if win>=0 else 1) if w>=700 else (win-1 if win<=0 else -1) if w<=-700 else 0
            dr=dr+1 if abs(s)<=8 and len(mv)>60 else 0
            if abs(win)>=5: res=1 if win>0 else 0; break
            if dr>=10: res=.5; break
            mv.append(m); b.push_uci(m)
        tot+=res if a==0 else 1-res
    pr.append(tot/2)
    N=len(pr); m=sum(pr)/N; sd=math.sqrt(sum((x-m)**2 for x in pr)/max(1,N-1)/N); el=lambda p:-400*math.log10(1/min(max(p,1e-3),.999)-1)
    if N%10==0: open(out,'w').write(f'{envs} {exes} nodes {nodes} hash {h}: {2*N} games {el(m):+.1f} [{el(m-1.96*sd):+.1f}, {el(m+1.96*sd):+.1f}]\n')
