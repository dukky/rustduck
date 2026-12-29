# stress.py BIN SECONDS "Opt=v,.." : right results, clean stops, no hang. Any reply later than 20 s counts as a hang.
import sys,time,random,select,chess
from eng import *
b,secs,o=sys.argv[1:]; O=[x.split('=') for x in o.split(',') if x]; rnd=random.Random(7)
class E2(Eng):
    def wait(s,limit=20):
        import threading
        t=threading.Timer(limit,s.p.kill); t.start(); sc=None; n=0; T0=time.time()
        while True:
            l=s.p.stdout.readline()
            if not l: raise SystemExit('HANG OR CRASH '+str(s.last))
            x=l.split()
            if 'score' in x: i=x.index('score'); sc=(x[i+1],int(x[i+2])); s.d=int(x[2])
            if x and x[0]=='bestmove': t.cancel(); return x[1],sc
    def ask(s,p,l): s.last=(p,l); s.w('position '+p); s.w('go '+l)
def eng(t): return E2('./'+b,[('Hash',16),('Threads',t),('Move Overhead',0)]+O)
# known results: mate in n (side to move), mated, forced draws
K=[('fen 6k1/5ppp/8/8/8/8/5PPP/3R2K1 w - - 0 1','mate',1),('fen 7k/8/5K2/6Q1/8/8/8/8 w - - 0 1','mate',2),
('fen r1bq2r1/b4pk1/p1pp1p2/1p2pP2/1P2P1PB/3P4/1PPQ2P1/R3K2R w - - 0 1','mate',2),('fen 8/8/8/8/8/4k3/4p3/4K3 b - - 0 1',None,None),
('fen 8/8/8/4k3/8/8/4K3/7N w - - 0 1','cp',0),('fen 7k/5Q2/8/8/8/8/8/K7 b - - 0 1','draw',0),('fen 8/8/8/8/8/2k5/2p5/2K5 w - - 0 1','draw',0),
('fen r5rk/5p1p/5R2/4B3/8/8/7P/7K w - - 0 1','mate',3),('fen 2q3k1/5ppp/8/8/8/8/5PPP/1R4K1 w - - 99 80','cp',0)]
bad=0
for t in (2,3,8):
    e=eng(t)
    for p,k,v in K*20:
        if k in(None,'draw'): continue
        e.new(); e.ask(p,'depth %d'%rnd.randint(6,12)); m,s=e.wait()
        if s!=(k,v): bad+=1; print('WRONG',t,p,s,(k,v))
    e.quit()
print('known results wrong:',bad,flush=True)
P=[l.rstrip().split(';')[1] for l in open('pos2.txt')]
end=time.time()+float(secs); n=0; late=[]; over=[]; ill=0; moves=0
E=[eng(t) for t in (8,)]+[eng(5)]
while time.time()<end:
    e=rnd.choice(E); p=rnd.choice(P); k=rnd.random(); n+=1
    if rnd.random()<.3: e.new()
    if k<.4:
        e.ask(p,'infinite'); time.sleep(rnd.choice([0,.001,.01,.05,.2])*rnd.random()); t=time.time(); e.w('stop'); m,_=e.wait(); late.append(time.time()-t)
    elif k<.6:
        ms=rnd.choice([1,5,20,60,150]); t=time.time(); e.ask(p,f'movetime {ms}'); m,_=e.wait(); over.append(time.time()-t-ms/1000)
    elif k<.8: e.ask(p,'nodes %d'%rnd.choice([1,50,2000,10000,200000])); m,_=e.wait()
    elif k<.9: e.ask(p,'depth %d'%rnd.randint(1,13)); m,_=e.wait()
    else: e.ask(p,'wtime %d btime %d winc 10 binc 10'%(rnd.randint(20,4000),rnd.randint(20,4000))); m,_=e.wait()
    q=p.split(' moves '); bd=chess.Board(q[0][4:]); [bd.push_uci(x) for x in (q[1].split() if len(q)>1 else [])]
    if chess.Move.from_uci(m) not in bd.legal_moves: ill+=1; print('ILLEGAL',p,m)
[e.quit() for e in E]
f=lambda v:'median %.1f, 99%% %.1f, worst %.1f ms'%tuple(1000*sorted(v)[int(q*(len(v)-1))] for q in(.5,.99,1))
print('searches',n,'illegal',ill,'| after stop:',f(late),'| over movetime:',f(over))
