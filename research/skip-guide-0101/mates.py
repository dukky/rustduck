# mates.py ENGINE "opts" ... : nodes until a mate first shows. Won positions of our games are played on by the plain engine (3,000 nodes a move) until it sees a mate in 3 or more; the test starts two plies before that
import subprocess,sys,math,re
OFF='LateSkip=0 LateDeal=0 Guide=0 SurvKeep=0'; P=[l.rstrip('\n').split(';') for l in open('pos.txt')]; P=[p[4] for p in sorted(P,key=lambda p:-abs(int(p[3])))[:int(sys.argv[2])]]; CAP=400000
p=subprocess.Popen(['nice','-19',sys.argv[1]],stdin=-1,stdout=-1,text=True); w=lambda s:(p.stdin.write(s+'\n'),p.stdin.flush())
def go(f,n,new=True):
    if new: w('ucinewgame')
    w(f'position fen {f}\ngo nodes {n}'); at=None; m=None
    while not (l:=p.stdout.readline()).startswith('bestmove'):
        x=re.search(r'score mate (-?\d+)',l); y=re.search(r' nodes (\d+)',l)
        if x and y:
            m=int(x[1])
            if at is None: at=int(y[1])
    return l.split()[1],m,at
T=[]
for f in P:
    f=f if ' moves ' in f else f+' moves'; hist=[f]
    for k in range(80):
        mv,m,_=go(hist[-1],3000,k==0)
        if m is not None and abs(m)>=3 and len(hist)>=3: T.append(hist[-3]); break
        if m is not None or mv in('(none)','0000'): break
        hist.append(hist[-1]+' '+mv)
def run(o):
    for x in (OFF+' '+o).split(): w('setoption name %s value %s'%tuple(x.split('=')))
    return [go(f,CAP)[2] for f in T]
B=run(''); I=[i for i,x in enumerate(B) if x and x>50]; print('positions',len(T),'mates found off',len(I),'median nodes',sorted(B[i] for i in I)[len(I)//2])
for o in sys.argv[3:]:
    R=run(o); x=[math.log((R[i] or CAP)/B[i]) for i in I]; m=sum(x)/len(x); s=(sum((y-m)**2 for y in x)/len(x)/len(x))**.5; print(o,f'nodes x{math.exp(m):.2f} [{math.exp(m-2*s):.2f}, {math.exp(m+2*s):.2f}], not found {sum(R[i] is None for i in I)}, over 5 times as many {sum(y>1.6 for y in x)}, under a fifth {sum(y<-1.6 for y in x)}',flush=True)
