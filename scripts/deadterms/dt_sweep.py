import subprocess,sys,json,re,math
class E:
    def __init__(s,path,h=16):
        s.p=subprocess.Popen(['nice',path],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True,bufsize=1)
        s.c('uci'); o=s.u('uciok'); s.opts={}
        for l in o:
            m=re.match(r'option name (\S+) type spin default (-?\d+) min (-?\d+) max (-?\d+)',l)
            if m: s.opts[m[1]]=tuple(map(int,m.groups()[1:]))
        s.c(f'setoption name Hash value {h}'); s.ready()
    def c(s,x): s.p.stdin.write(x+'\n')
    def u(s,t):
        o=[]
        while True:
            l=s.p.stdout.readline()
            if not l: raise SystemExit('died')
            o.append(l.strip())
            if l.startswith(t): return o
    def ready(s): s.c('isready'); s.u('readyok')
    def set(s,k,v): s.c(f'setoption name {k} value {v}')
    def go(s,pos,lim):
        s.c('ucinewgame'); s.c('position '+pos); s.c('go '+lim); o=s.u('bestmove')
        n=d=0;sc=''
        for l in o:
            m=re.match(r'info depth (\d+).*score (\S+ \S+).* nodes (\d+)',l)
            if m: d,sc,n=int(m[1]),m[2],int(m[3])
        return n,d,sc,o[-1]
P=json.load(open('bs_pos.json'))[2::5][:52]
def run(e,lim): return [e.go(p,lim) for p in P]
def cmp(b,r):
    ch=sum(x!=y for x,y in zip(b,r)); mv=sum(x[3]!=y[3] for x,y in zip(b,r))
    g=math.exp(sum(math.log(max(y[0],1)/max(x[0],1)) for x,y in zip(b,r))/len(b))
    dd=sum(y[1]-x[1] for x,y in zip(b,r))/len(b)
    return f'{ch}/{len(b)}',mv,round((g-1)*100,1),round(dd,2)
if __name__=='__main__':
    lim=sys.argv[1]; out=sys.argv[2]; only=sys.argv[3:]
    e=E('./dt_tune'); 
    import time; t=time.time(); base=run(e,lim); print('base',sum(x[0] for x in base),round(time.time()-t,1),'s',flush=True)
    assert run(e,lim)==base
    f=open(out,'a')
    skip={'Hash','Threads','Move','SyzygyProbeLimit','NodeTmBase','NodeTmScale','TmBasePct','TmOpponentClockPct','ScoreDropMargin','ScoreDropExtendPct','XStab0','XStab1','XStab2','XStab3','XStab4','XHardLimitFactor','XNodeTmMinDepth','XDefaultMovesToGo','XScoreDropMinDepth','XDecayPeriod','XDecayDiv','XTtAgeWeight'}
    for k,(d,lo,hi) in e.opts.items():
        if k in skip or (only and k not in only): continue
        vs=[]
        st=max(1,round(abs(d)*0.08)) if d else max(1,(hi-lo)//20)
        for v in [d-st,d+st, d//2 if d else lo, d*2 if d else hi]:
            v=max(lo,min(hi,v))
            if v!=d and v not in vs: vs.append(v)
        for v in vs:
            e.set(k,v); r=run(e,lim); e.set(k,d)
            f.write(json.dumps([k,d,v,lim,*cmp(base,r)])+'\n'); f.flush()
    assert run(e,lim)==base
    print('done',round(time.time()-t))
