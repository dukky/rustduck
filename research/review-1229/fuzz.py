import random,subprocess,sys,time
R=random.Random(int(sys.argv[2])); T=float(sys.argv[3])
p=subprocess.Popen([sys.argv[1]],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=open('fuzz.err','w'),text=True)
def s(x): p.stdin.write(x+'\n'); p.stdin.flush()
last=''
def wait(w):
    while True:
        l=p.stdout.readline()
        if not l:
            print('DIED',p.wait(),last); print(open('fuzz.err').read()[-1800:]); sys.exit(1)
        if l.startswith(w): return
def fen():
    b=[None]*64; ks=R.sample(range(64),2); b[ks[0]]='K'; b[ks[1]]='k'
    pool=R.choice(['PNBRQpnbrq','Qq','QQQNqqqn','Pp','NnQqRrBb','PPPPppppQqRrNnBb'])
    for _ in range(R.choice([0,2,6,14,30,45,62])):
        i=R.randrange(64)
        if b[i] in('K','k'): continue
        c=R.choice(pool)
        if c in 'Pp' and not 8<=i<56 and not (BACK and R.random()<.5): continue
        b[i]=c
    rows=[]
    for r in range(7,-1,-1):
        t='';e=0
        for x in b[8*r:8*r+8]:
            if x is None: e+=1
            else: t+=(str(e) if e else '')+x; e=0
        rows.append(t+(str(e) if e else ''))
    return '/'.join(rows)+' '+R.choice('wb')+' '+R.choice(['-','KQkq'])+' - 0 1'
BACK=len(sys.argv)>4
s('uci'); wait('uciok'); s('setoption name Hash value 4'); n=0; t=time.time()
while time.time()-t<T:
    if R.random()<.15: s('setoption name Threads value %d'%R.choice([1,1,2,4]))
    if R.random()<.1: s('ucinewgame')
    if R.random()<.05: s('setoption name UseNNUE value %s'%R.choice(['true','false'])); 
    elif R.random()<.2: s('setoption name UseNNUE value true')
    if R.random()<.03: s('setoption name EvalFile value %s'%R.choice(['nofile','','net/desc/h1024.net','net/nnue.bin','net/rel.bin','joined.bin']))
    last='startpos' if R.random()<.1 else 'fen '+fen()
    s('position '+last)
    if R.random()<.1: s('go infinite'); time.sleep(.1); s('stop')
    else: s('go nodes %d'%R.choice([1,200,1500,6000]))
    wait('bestmove'); n+=1
s('quit'); print('ok',n,'positions, exit',p.wait())
