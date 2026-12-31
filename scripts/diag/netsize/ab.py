# ab.py ROUNDS POSFILE DEPTH CORES name=binary[,Opt=val..] ... : interleaved runs, CPU time a node of each against the first
import sys,subprocess,os,random,math,threading,statistics as st,json
R,P,D,cores=int(sys.argv[1]),sys.argv[2],sys.argv[3],[c for c in sys.argv[4].split(',')]
arms=[]
for a in sys.argv[5:]:
    n,b=a.split('=',1); b=b.split(','); arms.append((n,b[0],[o.split('=') for o in b[1:]]))
fens=[l.strip() for l in open(P)]
PERF=os.environ.get('PERF')
def run(arm,core):
    n,b,o=arm
    s=''.join('relsplit %s\n'%x[1] if x[0]=='out' else 'setoption name %s value %s\n'%tuple(x) for x in [['Hash','64']]+o)
    for f in fens: s+='ucinewgame\nposition fen %s\ngo depth %s\n'%(f,D)
    cmd=[b] if core=='-' else ['taskset','-c',core,b]
    if PERF: cmd=[PERF,'stat','-x,','-e',os.environ.get('EV','cycles:u'),'-o','/dev/shm/p%s'%core]+cmd
    p=subprocess.Popen(cmd,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.DEVNULL)
    out=p.communicate((s+'quit\n').encode())[0].decode()
    nodes=t=0;last=None
    for l in out.split('\n'):
        if l.startswith('info depth'): last=l.split()
        if l.startswith('bestmove'): nodes+=int(last[last.index('nodes')+1]); t+=int(last[last.index('time')+1])
    if PERF:
        t=int([l for l in open('/dev/shm/p%s'%core) if ',cycles' in l or ',L' in l or ',inst' in l][0].split(',')[0])-START.get((n,core),0)
    return nodes,t
START={}
def run0(arm,core):
    n,b,o=arm
    s=''.join('setoption name %s value %s\n'%tuple(x) for x in [['Hash','64']])+''.join('ucinewgame\nposition fen %s\n'%f for f in fens)
    f0='/dev/shm/p%s'%core
    subprocess.run(['taskset','-c',core,PERF,'stat','-x,','-e',os.environ.get('EV','cycles:u'),'-o',f0,b],input=(s+'quit\n').encode(),stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    return int([l for l in open(f0) if ',cycles' in l or ',L' in l or ',inst' in l][0].split(',')[0])
res=[]
def work(core,seed):
    rnd=random.Random(seed)
    if PERF:
        for a in arms:
            keep=fens[:]
            START[(a[0],core)]=min(run0(a,core) for _ in range(3))
    for r in range(R):
        o=list(range(len(arms))); rnd.shuffle(o); x=[None]*len(arms)
        for i in o+o[::-1]:
            n,t=run(arms[i],core); x[i]=(n,t) if x[i] is None else (n,(x[i][1]+t)/2)
        res.append((core,x))
T=[threading.Thread(target=work,args=(c,i)) for i,c in enumerate(cores)]
[t.start() for t in T];[t.join() for t in T]
for i,a in enumerate(arms):
    v=[math.log((x[i][1]/x[i][0])/(x[0][1]/x[0][0])) for c,x in res]; w=[math.log(x[i][1]/x[0][1]) for c,x in res]
    f=lambda v:(100*(math.exp(st.mean(v))-1),196*st.stdev(v)/len(v)**.5 if len(v)>1 else 0,100*(math.exp(st.median(v))-1))
    tr=sorted(v); k=len(tr)//10; tr=tr[k:len(tr)-k]
    print('%-12s nodes %d  time a node %+.2f%% +-%.2f (median %+.2f, trimmed %+.2f)  time %+.2f%% +-%.2f  nps %.0fk'%(a[0],res[0][1][i][0],*f(v),100*(math.exp(st.mean(tr))-1),*f(w)[:2],st.median(x[i][0]/x[i][1] for c,x in res)))
if os.environ.get('RAW'): open(os.environ['RAW'],'a').write(json.dumps({'arms':[a[0] for a in arms],'args':sys.argv[1:5],'res':res})+'\n')
